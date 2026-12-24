use std::{
    collections::{HashMap, VecDeque},
    os::fd::{AsFd, AsRawFd, BorrowedFd},
    path::Path,
    sync::mpsc::{self, Receiver, TryRecvError},
};
use libseat::{Device, Seat, SeatEvent};
use crate::{SessionDevice, SessionError, SessionEvent, SessionResult};

/// Owns one system seat and the devices opened through it.
pub struct AureaSession {
    seat: Seat,
    seat_name: String,
    events: Receiver<SessionEvent>,
    pending: VecDeque<SessionEvent>,
    devices: HashMap<u64, Device>,
    next_device_id: u64,
    active: bool,
}
impl AureaSession {
    /// Opens a seat using the system-selected libseat backend.
    pub fn open() -> SessionResult<Self> {
        let (sender, events) = mpsc::channel();
        let mut seat = Seat::open(move |seat, event| {
            let translated = match event {
                SeatEvent::Enable => SessionEvent::Activate,
                SeatEvent::Disable => {
                    // libseat requires the disable event to be acknowledged promptly.
                    if seat.disable().is_err() {
                        let _ = sender.send(SessionEvent::Pause);
                        return;
                    }
                    SessionEvent::Pause
                }
            };
            let _ = sender.send(translated);
        }).map_err(|e| SessionError::new("Unable to acquire system seat", e))?;
        let seat_name = seat.name().to_owned();
        seat.dispatch(0).map_err(|e| SessionError::new("Unable to dispatch initial seat state", e))?;
        let mut this = Self { seat, seat_name, events, pending: VecDeque::new(), devices: HashMap::new(), next_device_id: 1, active: false };
        this.collect_events();
        Ok(this)
    }
    pub fn seat_name(&self) -> &str { &self.seat_name }
    pub fn is_active(&self) -> bool { self.active }
    pub fn event_fd(&mut self) -> SessionResult<BorrowedFd<'_>> {
        self.seat.get_fd().map_err(|e| SessionError::new("Unable to obtain seat event descriptor", e))
    }

    /// Creates an owned Calloop readiness source for the libseat event FD.
    /// The caller must invoke `dispatch` when the source becomes readable.
    pub fn create_event_source(
        &mut self,
    ) -> SessionResult<calloop::generic::Generic<std::os::fd::OwnedFd>> {
        use calloop::{generic::Generic, Interest, Mode};
        let descriptor = self.event_fd()?
            .try_clone_to_owned()
            .map_err(|error| SessionError::new("Unable to duplicate seat event descriptor", error))?;
        Ok(Generic::new(descriptor, Interest::READ, Mode::Level))
    }
    /// Dispatches pending libseat events and returns the resulting transitions.
    pub fn dispatch(&mut self) -> SessionResult<Vec<SessionEvent>> {
        self.seat.dispatch(0).map_err(|e| SessionError::new("Unable to dispatch seat events", e))?;
        self.collect_events();
        Ok(self.pending.drain(..).collect())
    }
    fn collect_events(&mut self) {
        loop {
            match self.events.try_recv() {
                Ok(event) => { self.active = event == SessionEvent::Activate; self.pending.push_back(event); }
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
    }
    /// Opens a device through libseat and returns an owned descriptor duplicate.
    /// The original libseat device remains registered until close_device is called.
    pub fn open_device(&mut self, path: impl AsRef<Path>) -> SessionResult<SessionDevice> {
        if !self.active { return Err(SessionError::policy("Cannot open a device while the session is inactive")); }
        let next_id = self.next_device_id.checked_add(1)
            .ok_or_else(|| SessionError::policy("Session device identity space exhausted"))?;
        let device = self.seat.open_device(&path).map_err(|error| {
            SessionError::new("Unable to open session device", error)
        })?;
        let descriptor = match device.as_fd().try_clone_to_owned() {
            Ok(descriptor) => descriptor,
            Err(error) => {
                let close_error = self.seat.close_device(device).err();
                return Err(match close_error {
                    Some(close_error) => SessionError::new(
                        "Unable to duplicate session device descriptor; device rollback also failed",
                        format!("{error}; {close_error}"),
                    ),
                    None => SessionError::new(
                        "Unable to duplicate session device descriptor",
                        error,
                    ),
                });
            }
        };
        // Keep a stable registration ID separate from the recyclable raw FD.
        let id = self.next_device_id;
        self.next_device_id = next_id;
        self.devices.insert(id, device);
        Ok(SessionDevice::new(crate::SessionDeviceId::new(id), descriptor))
    }
    /// Closes the libseat registration associated with an opened device.
    pub fn close_device(&mut self, device: SessionDevice) -> SessionResult<()> {
        let id = device.id().get();
        drop(device);
        let Some(registered) = self.devices.remove(&id) else { return Err(SessionError::policy("Device is not registered with this session")); };
        self.seat.close_device(registered).map_err(|e| SessionError::new("Unable to close session device", e))
    }
    /// Closes every device registration owned by this session.
    ///
    /// Callers must first stop all device consumers and drop their descriptor
    /// duplicates. This method always attempts to close every registration.
    pub fn close_all_devices(&mut self) -> SessionResult<()> {
        let devices = std::mem::take(&mut self.devices);
        let mut first_error = None;
        for (_, device) in devices {
            if let Err(error) = self.seat.close_device(device) {
                first_error.get_or_insert_with(|| SessionError::new("Unable to close session device", error));
            }
        }
        match first_error { Some(error) => Err(error), None => Ok(()) }
    }

    pub fn switch_session(&mut self, vt: i32) -> SessionResult<()> {
        self.seat.switch_session(vt).map_err(|e| SessionError::new("Unable to switch session", e))
    }
}

impl Drop for AureaSession {
    fn drop(&mut self) {
        // Best-effort cleanup: normal shutdown should call close_all_devices
        // after consumers release their duplicated descriptors.
        let devices = std::mem::take(&mut self.devices);
        for (_, device) in devices {
            if let Err(error) = self.seat.close_device(device) {
                eprintln!("AureaOS session device cleanup failed: {error}");
            }
        }
    }
}
