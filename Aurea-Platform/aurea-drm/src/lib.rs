//! AureaOS-owned DRM identity, inventory and mode-transition contracts.
mod device_identity;
mod device_registry;
mod edid;
mod mode_transition;
mod resources;

pub use device_identity::DrmDeviceIdentity;
pub use device_registry::{DrmDeviceInfo, DrmDeviceRegistry, DrmDeviceRegistryError};
pub use edid::{EdidIdentity, EdidIdentityError, parse_edid_identity};
pub use mode_transition::{EmptyFrameAction, ModeTransitionState, StagedFrameProgress};
pub use resources::{
    DrmConnectorId, DrmConnectorInterface, DrmConnectorResources, DrmConnectorStatus, DrmCrtcId, DrmDisplayMode,
    DrmFramebufferId, DrmModeCatalogIdentity, DrmNativeModeSelection, DrmNativeModeTiming,
    DrmPlaneId, DrmResourceSnapshot,
};
