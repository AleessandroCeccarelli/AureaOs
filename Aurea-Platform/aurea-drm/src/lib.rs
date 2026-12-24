//! AureaOS-owned DRM identity, inventory and mode-transition contracts.
mod device_identity;
mod device_registry;
mod mode_transition;

pub use device_identity::DrmDeviceIdentity;
pub use device_registry::{DrmDeviceInfo, DrmDeviceRegistry, DrmDeviceRegistryError};
pub use mode_transition::{EmptyFrameAction, ModeTransitionState, StagedFrameProgress};
