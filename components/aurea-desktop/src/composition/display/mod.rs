// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session-mediated admission of native Display devices.

mod admission;
mod owner;

pub(crate) use admission::{AdmittedDrmDevice, admit_drm_candidate};
pub(crate) use owner::DisplayDeviceOwner;
