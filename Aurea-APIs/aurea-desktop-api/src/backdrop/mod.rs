// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Technology-independent backdrop policy shared by system surfaces and apps.

mod blur;
mod policy;
mod saturation;
mod snapshot;
mod surface;

pub use blur::{BackdropBlur, BackdropBlurQuality};
pub use policy::BackdropPolicy;
pub use saturation::BackdropSaturation;
pub use snapshot::BackdropSnapshot;
pub use surface::BackdropStyle;
