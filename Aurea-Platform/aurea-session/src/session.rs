use crate::{SessionDevice, SessionError, SessionEvent, SessionResult};

mod device_access;
pub use device_access::SessionDeviceAccess;
use libseat::{Device, Seat, SeatEvent};
use std::{
    collections::{HashMap, VecDeque},
    os::fd::{AsFd, BorrowedFd},
    rc::Rc,
    sync::mpsc::{self, Receiver, TryRecvError},
};

/// Owns one system seat and the devices opened through it.
pub struct AureaSession {
    seat: Seat,
    seat_name: String,
    events: Receiver<SessionEvent>,
    pending: VecDeque<SessionEvent>,
    devices: HashMap<u64, DeviceRegistration>,
    next_device_id: u64,
    device_identity: Rc<()>,
    active: bool,
    disable_pending: bool,
}
enum DeviceRegistration {
    Open(Device),
    CloseFailed { diagnostic: String },
}

/// A snapshot of one libseat registration whose close outcome is unresolved.
///
/// This contains diagnostics only: it never exposes the consumed libseat
/// handle, a descriptor, or a retry capability.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionDeviceCloseFailure {
    pub id: u64,
    pub diagnostic: String,
}

impl AureaSession {
    /// Opens a seat using the system-selected libseat backend.
    pub fn open() -> SessionResult<Self> {
        let (sender, events) = mpsc::channel();
        let mut seat = Seat::open(move |_seat, event| {
            // The callback only records the transition. Domain consumers must
            // quiesce after dispatch returns and before acknowledge_disable().
            let translated = match event {
                SeatEvent::Enable => SessionEvent::Activate,
                SeatEvent::Disable => SessionEvent::Pause,
            };
            let _ = sender.send(translated);
        })
        .map_err(|e| SessionError::new("Unable to acquire system seat", e))?;
        let seat_name = seat.name().to_owned();
        seat.dispatch(0)
            .map_err(|e| SessionError::new("Unable to dispatch initial seat state", e))?;
        let mut this = Self {
            seat,
            seat_name,
            events,
            pending: VecDeque::new(),
            devices: HashMap::new(),
            next_device_id: 1,
            device_identity: Rc::new(()),
            active: false,
            disable_pending: false,
        };
        this.collect_events();
        Ok(this)
    }
    pub fn seat_name(&self) -> &str {
        &self.seat_name
    }
    pub fn is_active(&self) -> bool {
        self.active
    }
    pub fn event_fd(&mut self) -> SessionResult<BorrowedFd<'_>> {
        self.seat
            .get_fd()
            .map_err(|e| SessionError::new("Unable to obtain seat event descriptor", e))
    }

    /// Creates an owned Calloop readiness source for the libseat event FD.
    /// The caller must invoke `dispatch` when the source becomes readable.
    pub fn create_event_source(
        &mut self,
    ) -> SessionResult<calloop::generic::Generic<std::os::fd::OwnedFd>> {
        use calloop::{Interest, Mode, generic::Generic};
        let descriptor = self.event_fd()?.try_clone_to_owned().map_err(|error| {
            SessionError::new("Unable to duplicate seat event descriptor", error)
        })?;
        Ok(Generic::new(descriptor, Interest::READ, Mode::Level))
    }
    /// Dispatches pending libseat events and returns the resulting transitions.
    pub fn dispatch(&mut self) -> SessionResult<Vec<SessionEvent>> {
        self.seat
            .dispatch(0)
            .map_err(|e| SessionError::new("Unable to dispatch seat events", e))?;
        self.collect_events();
        Ok(self.pending.drain(..).collect())
    }
    fn collect_events(&mut self) {
        loop {
            match self.events.try_recv() {
                Ok(event) => {
                    match event {
                        SessionEvent::Activate if !self.disable_pending => self.active = true,
                        SessionEvent::Pause => {
                            self.active = false;
                            self.disable_pending = true;
                        }
                        SessionEvent::Activate => {}
                    }
                    self.pending.push_back(event);
                }
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
    }
    /// Acknowledges a pending libseat Disable after every session participant
    /// has quiesced and released its registrations.
    ///
    /// This must be called outside the libseat callback and only after the
    /// composition-owned session coordinator has collected successful
    /// participant outcomes. A failed acknowledgement leaves the session
    /// inactive and the transition pending.
    pub fn acknowledge_disable(&mut self) -> SessionResult<()> {
        if !self.disable_pending {
            return Err(SessionError::policy(
                "There is no pending session disable to acknowledge",
            ));
        }
        self.seat
            .disable()
            .map_err(|error| SessionError::new("Unable to acknowledge session disable", error))?;
        self.disable_pending = false;
        self.active = false;
        Ok(())
    }

    // Device admission is implemented in the focused device_access module.
    /// Closes the libseat registration associated with an opened device.
    pub fn close_device(&mut self, device: SessionDevice) -> SessionResult<()> {
        if !device.belongs_to(&self.device_identity) {
            return Err(SessionError::policy(
                "Device token belongs to a different AureaOS session",
            ));
        }
        let id = device.id().get();
        drop(device);
        let Some(registration) = self.devices.remove(&id) else {
            return Err(SessionError::policy(
                "Device is not registered with this session",
            ));
        };
        let registered = match registration {
            DeviceRegistration::Open(registered) => registered,
            DeviceRegistration::CloseFailed { diagnostic } => {
                self.devices
                    .insert(id, DeviceRegistration::CloseFailed { diagnostic });
                return Err(SessionError::policy(
                    "Device registration is already in an unresolved close-failed state",
                ));
            }
        };
        self.seat.close_device(registered).map_err(|error| {
            let diagnostic = error.to_string();
            self.devices.insert(
                id,
                DeviceRegistration::CloseFailed {
                    diagnostic: diagnostic.clone(),
                },
            );
            SessionError::new(
                "Unable to close session device; registration outcome is unresolved",
                diagnostic,
            )
        })
    }
    /// Closes every device registration owned by this session.
    ///
    /// Callers must first stop all device consumers and drop their descriptor
    /// duplicates. This method always attempts to close every registration.
    pub fn close_all_devices(&mut self) -> SessionResult<()> {
        let devices = std::mem::take(&mut self.devices);
        let mut failures = Vec::new();
        for (id, registration) in devices {
            match registration {
                DeviceRegistration::Open(device) => {
                    if let Err(error) = self.seat.close_device(device) {
                        let diagnostic = error.to_string();
                        self.devices.insert(
                            id,
                            DeviceRegistration::CloseFailed {
                                diagnostic: diagnostic.clone(),
                            },
                        );
                        failures.push(format!("registration {id}: {diagnostic}"));
                    }
                }
                DeviceRegistration::CloseFailed { diagnostic } => {
                    self.devices.insert(
                        id,
                        DeviceRegistration::CloseFailed {
                            diagnostic: diagnostic.clone(),
                        },
                    );
                    failures.push(format!("registration {id}: {diagnostic}"));
                }
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(SessionError::new(
                "One or more session device registrations remain unresolved",
                failures.join("; "),
            ))
        }
    }

    /// Returns diagnostic snapshots for unresolved registrations.
    ///
    /// The snapshots are observational only and cannot be used to retry a
    /// close operation whose libseat device handle has already been consumed.
    pub fn unresolved_close_failures(&self) -> Vec<SessionDeviceCloseFailure> {
        self.devices
            .iter()
            .filter_map(|(id, registration)| match registration {
                DeviceRegistration::Open(_) => None,
                DeviceRegistration::CloseFailed { diagnostic } => {
                    Some(SessionDeviceCloseFailure {
                        id: *id,
                        diagnostic: diagnostic.clone(),
                    })
                }
            })
            .collect()
    }

    pub fn switch_session(&mut self, vt: i32) -> SessionResult<()> {
        self.seat
            .switch_session(vt)
            .map_err(|e| SessionError::new("Unable to switch session", e))
    }
}

impl Drop for AureaSession {
    fn drop(&mut self) {
        // Best-effort cleanup: normal shutdown should call close_all_devices
        // after consumers release their duplicated descriptors.
        let devices = std::mem::take(&mut self.devices);
        for (id, registration) in devices {
            match registration {
                DeviceRegistration::Open(device) => {
                    if let Err(error) = self.seat.close_device(device) {
                        eprintln!(
                            "AureaOS session device cleanup failed for registration {id}: {error}"
                        );
                    }
                }
                DeviceRegistration::CloseFailed { diagnostic } => {
                    eprintln!(
                        "AureaOS session device registration {id} remained unresolved before session drop: {diagnostic}"
                    );
                }
            }
        }
    }
}
