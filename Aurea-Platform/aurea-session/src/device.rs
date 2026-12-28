use std::{
    os::fd::{AsFd, BorrowedFd, OwnedFd},
    rc::Rc,
};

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

/// An owned descriptor granted by one specific session instance.
///
/// The private Rc identity binds the token to its creating AureaSession. It is
/// intentionally neither exposed nor transferable as a session identity.
#[derive(Debug)]
pub struct SessionDevice {
    id: SessionDeviceId,
    session_identity: Rc<()>,
    descriptor: OwnedFd,
}

impl SessionDevice {
    pub(crate) fn new(id: SessionDeviceId, session_identity: Rc<()>, descriptor: OwnedFd) -> Self {
        Self {
            id,
            session_identity,
            descriptor,
        }
    }

    pub(crate) fn belongs_to(&self, identity: &Rc<()>) -> bool {
        Rc::ptr_eq(&self.session_identity, identity)
    }

    pub fn id(&self) -> SessionDeviceId {
        self.id
    }
    pub fn as_fd(&self) -> BorrowedFd<'_> {
        self.descriptor.as_fd()
    }
    /// Duplicates the descriptor for a session-owned consumer such as libinput.
    pub fn try_clone_fd(&self) -> std::io::Result<OwnedFd> {
        self.descriptor.try_clone()
    }
}

impl AsFd for SessionDevice {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.descriptor.as_fd()
    }
}

#[cfg(test)]
#[path = "../tests/unit/device_tests.rs"]
mod tests;
