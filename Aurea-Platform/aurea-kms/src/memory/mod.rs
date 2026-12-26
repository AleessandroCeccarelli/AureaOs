// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! DRM/GBM backing allocations and kernel resource guards.

mod framebuffer;
mod gbm;
mod mode_blob;

pub use framebuffer::{KmsFramebuffer, KmsFramebufferDestroyError, KmsPlanarFramebuffer};
pub use gbm::{GbmDeviceManager, GbmDeviceManagerError};
pub use mode_blob::KmsModeBlob;
