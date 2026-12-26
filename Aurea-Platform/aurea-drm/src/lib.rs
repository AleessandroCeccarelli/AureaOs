//! AureaOS-owned DRM identity, inventory and mode-transition contracts.
mod device_identity;
mod edid;
mod device_registry;
mod mode_transition;
mod resources;

pub use device_identity::DrmDeviceIdentity;
pub use edid::{EdidIdentity, EdidIdentityError, parse_edid_identity};
pub use device_registry::{DrmDeviceInfo, DrmDeviceRegistry, DrmDeviceRegistryError};
pub use mode_transition::{EmptyFrameAction, ModeTransitionState, StagedFrameProgress};
pub use resources::{DrmConnectorId, DrmConnectorResources, DrmConnectorStatus, DrmCrtcId, DrmDisplayMode, DrmFramebufferId, DrmPlaneId, DrmResourceSnapshot};
