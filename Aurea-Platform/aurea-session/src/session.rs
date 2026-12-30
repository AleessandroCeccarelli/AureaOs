use crate::{SessionDevice, SessionError, SessionEvent, SessionResult};

mod backend;
mod device_access;
pub use device_access::SessionDeviceAccess;

use backend::{LibseatBackend, LibseatDevice};
use std::{
    collections::{HashMap, VecDeque},
    os::fd::OwnedFd,
    rc::Rc,
};

/// Owns one system seat and the devices opened through it.
pub struct AureaSession {
    backend: LibseatBackend,
    pending: VecDeque<SessionEvent>,
    devices: HashMap<u64, DeviceRegistration>,
    next_device_id: u64,
    device_identity: Rc<()>,
    active: bool,
    disable_pending: bool,
}

enum DeviceRegistration {
    Open(LibseatDevice),
    CloseFailed { diagnostic: String },
}

/// A snapshot of one backend registration whose close outcome is unresolved.
///
/// This contains diagnostics only: it never exposes a backend handle, a
/// descriptor, or a retry capability.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionDeviceCloseFailure {
    pub id: u64,
    pub diagnostic: String,
}

impl AureaSession {
    /// Opens a seat using the configured private session backend.
    pub fn open() -> SessionResult<Self> {
        let (backend, initial_events) = LibseatBackend::open()?;
        let mut this = Self {
            backend,
            pending: VecDeque::new(),
            devices: HashMap::new(),
            next_device_id: 1,
            device_identity: Rc::new(()),
            active: false,
            disable_pending: false,
        };
        this.collect_events(initial_events);
        Ok(this)
    }

    pub fn seat_name(&self) -> &str {
        self.backend.seat_name()
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Creates an owned Calloop readiness source for the backend event FD.
    /// The caller must invoke `dispatch` when the source becomes readable.
    pub fn create_event_source(
        &mut self,
    ) -> SessionResult<calloop::generic::Generic<OwnedFd>> {
        self.backend.create_event_source()
    }

    /// Dispatches backend events and returns the resulting transitions.
    pub fn dispatch(&mut self) -> SessionResult<Vec<SessionEvent>> {
        let events = self.backend.dispatch()?;
        self.collect_events(events);
        Ok(self.pending.drain(..).collect())
    }

    fn collect_events(&mut self, events: Vec<SessionEvent>) {
        for event in events {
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
    }

    /// Acknowledges a pending backend Disable after the required session
    /// participants have quiesced and released their registrations.
    pub fn acknowledge_disable(&mut self) -> SessionResult<()> {
        if !self.disable_pending {
            return Err(SessionError::policy(
                "There is no pending session disable to acknowledge",
            ));
        }
        self.backend.acknowledge_disable()?;
        self.disable_pending = false;
        self.active = false;
        Ok(())
    }

    /// Closes the backend registration associated with an opened device.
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
        self.backend.close_device(registered).map_err(|diagnostic| {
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
                    if let Err(diagnostic) = self.backend.close_device(device) {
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
        self.backend.switch_session(vt)
    }
}

impl Drop for AureaSession {
    fn drop(&mut self) {
        let devices = std::mem::take(&mut self.devices);
        for (id, registration) in devices {
            match registration {
                DeviceRegistration::Open(device) => {
                    if let Err(error) = self.backend.close_device(device) {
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

impl AureaSession {
    pub(super) fn backend_open_device(
        &mut self,
        path: impl AsRef<std::path::Path>,
    ) -> SessionResult<LibseatDevice> {
        self.backend.open_device(path)
    }

    pub(super) fn register_device(
        &mut self,
        device: LibseatDevice,
    ) -> (u64, Rc<()>) {
        let id = self.next_device_id;
        self.devices.insert(id, DeviceRegistration::Open(device));
        (id, Rc::clone(&self.device_identity))
    }

    pub(super) fn reject_backend_device(
        &mut self,
        device: LibseatDevice,
        next_id: u64,
        reason: impl ToString,
    ) -> SessionResult<SessionDevice> {
        let reason = reason.to_string();
        match self.backend.close_device(device) {
            Ok(()) => Err(SessionError::new("Session device admission rejected", reason)),
            Err(close_error) => {
                let id = self.next_device_id;
                self.next_device_id = next_id;
                let diagnostic = format!("{reason}; rollback: {close_error}");
                self.devices.insert(
                    id,
                    DeviceRegistration::CloseFailed {
                        diagnostic: diagnostic.clone(),
                    },
                );
                Err(SessionError::new(
                    "Session device admission failed and backend rollback remains unresolved",
                    diagnostic,
                ))
            }
        }
    }

    pub(super) fn next_device_id(&self) -> SessionResult<u64> {
        self.next_device_id
            .checked_add(1)
            .ok_or_else(|| SessionError::policy("Session device identity space exhausted"))
    }

    pub(super) fn commit_device_id(&mut self, next_id: u64) {
        self.next_device_id = next_id;
    }
}
