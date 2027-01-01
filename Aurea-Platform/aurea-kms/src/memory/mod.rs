// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! DRM/GBM backing allocations and kernel resource guards.

mod compatibility;
mod frame_upload;
mod framebuffer;
mod gbm;
mod mode_blob;
mod owned_framebuffer;
mod scanout;

pub(super) use compatibility::intersect_scanout_capabilities;
pub use compatibility::{GbmScanoutCompatibility, select_gbm_scanout_candidate};
pub use frame_upload::{KmsCpuFrame, KmsFrameUploadError, KmsFrameUploadManager};
pub use framebuffer::{KmsFramebuffer, KmsFramebufferDestroyError, KmsPlanarFramebuffer};
pub use gbm::{BufferObjectFlags as KmsScanoutUsage, Modifier as KmsScanoutModifier};
pub use gbm::{GbmDeviceManager, GbmDeviceManagerError};
pub use mode_blob::{KmsModeBlob, KmsModeBlobDestroyError};
pub use owned_framebuffer::{KmsFramebufferAllocationMetadata, KmsOwnedPlanarFramebuffer};
pub use scanout::{
    KmsGbmScanoutFramebuffer, KmsOwnedGbmScanoutFramebuffer, KmsScanoutFramebufferAllocator,
    KmsScanoutFramebufferError, KmsScanoutLayout,
};
