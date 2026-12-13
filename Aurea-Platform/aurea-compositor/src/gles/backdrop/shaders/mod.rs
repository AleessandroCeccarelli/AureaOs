// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Small, independently compiled backdrop shader stages.
//!
//! The horizontal and vertical passes are deliberately separate. This keeps
//! each pass's sampling direction explicit and lets the compositor skip the
//! entire pipeline when no translucent surface intersects the damaged area.

mod horizontal;
mod vertical;\nmod saturation;

pub use horizontal::{HORIZONTAL_BLUR_FRAGMENT_SHADER, horizontal_blur_uniforms};
pub use vertical::{VERTICAL_BLUR_FRAGMENT_SHADER, vertical_blur_uniforms};\npub use saturation::{SATURATION_FRAGMENT_SHADER, saturation_uniforms};
