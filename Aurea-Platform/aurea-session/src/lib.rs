//! AureaOS-owned session lifecycle and privileged device access.
mod device;
mod error;
mod event;
mod session;
pub use device::{SessionDevice, SessionDeviceId};
pub use error::{SessionError, SessionResult};
pub use event::SessionEvent;
pub use session::{AureaSession, SessionDeviceAccess, SessionDeviceCloseFailure};
