use std::os::fd::{AsFd, BorrowedFd, OwnedFd};

/// Stable registration identity assigned by the owning AureaOS seat session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SessionDeviceId(u64);

impl SessionDeviceId {
    pub(crate) fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

/// An owned descriptor granted by the active session.
#[derive(Debug)]
pub struct SessionDevice {
    id: SessionDeviceId,
    descriptor: OwnedFd,
}

impl SessionDevice {
    pub(crate) fn new(id: SessionDeviceId, descriptor: OwnedFd) -> Self {
        Self { id, descriptor }
    }

    pub fn id(&self) -> SessionDeviceId {
        self.id
    }

    pub fn as_fd(&self) -> BorrowedFd<'_> {
        self.descriptor.as_fd()
    }

    pub fn into_fd(self) -> OwnedFd {
        self.descriptor
    }
}
