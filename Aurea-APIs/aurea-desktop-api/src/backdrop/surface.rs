// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Material request attached to an individual backdrop-aware surface.

use crate::appearance::SemanticColorRole;
use super::{BackdropBlur, BackdropSaturation};

/// Backdrop material intent. The compositor chooses the GLES implementation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackdropStyle {
    pub enabled: bool,
    pub material: SemanticColorRole,
    pub blur: BackdropBlur,
    pub saturation: BackdropSaturation,
}

impl Default for BackdropStyle {
    fn default() -> Self {
        Self {
            enabled: false,
            material: SemanticColorRole::GlassSurface,
            blur: BackdropBlur::default(),
            saturation: BackdropSaturation::default(),
        }
    }
}

impl BackdropStyle {
    pub fn is_valid(self) -> bool {
        self.blur.is_valid() && self.saturation.is_valid()
    }
}
