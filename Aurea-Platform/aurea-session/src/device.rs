use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
/// An owned descriptor granted by the active session.
#[derive(Debug)]
pub struct SessionDevice { descriptor: OwnedFd }
impl SessionDevice {
    pub(crate) fn new(descriptor: OwnedFd) -> Self { Self { descriptor } }
    pub fn as_fd(&self) -> BorrowedFd<'_> { self.descriptor.as_fd() }
    pub fn into_fd(self) -> OwnedFd { self.descriptor }
}
