// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! CPU frame validation and upload into a fresh GBM scanout allocation.

mod error;
mod frame;
mod manager;

pub use error::KmsFrameUploadError;
pub use frame::KmsCpuFrame;
pub use manager::KmsFrameUploadManager;
