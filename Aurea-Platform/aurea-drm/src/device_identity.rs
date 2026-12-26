use std::{fmt, fs, num::NonZeroU64, os::unix::fs::MetadataExt, path::Path};

/// Stable identity for one kernel DRM device node during its device lifetime.
///
/// The value is the Linux device number (dev_t), not a device-node path.
/// Paths and connector IDs are discovery attributes, never identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DrmDeviceIdentity(NonZeroU64);

impl DrmDeviceIdentity {
    /// Creates an identity from the kernel device number.
    pub fn from_device_number(device_number: u64) -> Option<Self> {
        NonZeroU64::new(device_number).map(Self)
    }

    /// Resolves identity from the kernel device node metadata.
    ///
    /// The path is used only to read st_rdev; its spelling is never part of identity.
    pub fn from_device_path(path: impl AsRef<Path>) -> std::io::Result<Option<Self>> {
        let metadata = fs::metadata(path)?;
        Ok(Self::from_device_number(metadata.rdev()))
    }

    /// Returns the underlying Linux device number.
    pub const fn device_number(self) -> u64 {
        self.0.get()
    }
}

impl fmt::Display for DrmDeviceIdentity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "drm:{:x}", self.device_number())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_zero_device_number() {
        assert!(DrmDeviceIdentity::from_device_number(0).is_none());
    }
    #[test]
    fn preserves_kernel_device_number() {
        let identity = DrmDeviceIdentity::from_device_number(0x1234).unwrap();
        assert_eq!(identity.device_number(), 0x1234);
        assert_eq!(identity.to_string(), "drm:1234");
    }
}
