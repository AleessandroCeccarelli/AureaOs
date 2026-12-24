//! AureaOS-owned DRM identity, inventory and mode-transition contracts.
mod device_identity;
mod mode_transition;
pub use device_identity::DrmDeviceIdentity;
pub use mode_transition::{EmptyFrameAction, ModeTransitionState, StagedFrameProgress};
