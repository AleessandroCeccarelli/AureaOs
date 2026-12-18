// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Declarative material policy for compositor-owned translucent surfaces.
//!
//! This module contains visual parameters only. GPU resources and shader
//! programs remain owned by the output-local backdrop manager.

/// Visual family used by an AureaOS translucent surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BackdropMaterialKind {
    /// Windows-inspired translucent surface with blur, tint and restrained color.
    #[default]
    Acrylic,
    /// Lower-frequency, quieter surface for persistent desktop chrome.
    Mica,
    /// Stronger blur and opacity for transient overlays.
    FrostedGlass,
}

/// Immutable, validated visual parameters for one backdrop surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BackdropMaterial {
    kind: BackdropMaterialKind,
    blur_radius_px: f32,
    saturation: f32,
    tint_rgba: [f32; 4],
    opacity: f32,
}

impl Default for BackdropMaterial {
    fn default() -> Self {
        Self::acrylic()
    }
}

impl BackdropMaterial {
    /// Restrained Acrylic for floating shell surfaces: visible depth, readable content.
    pub const fn acrylic() -> Self {
        Self {
            kind: BackdropMaterialKind::Acrylic,
            blur_radius_px: 12.0,
            saturation: 1.06,
            tint_rgba: [0.82, 0.88, 0.96, 1.0],
            opacity: 0.78,
        }
    }

    /// Dark-scheme Acrylic: graphite tint, cool blue bias and restrained translucency.
    pub const fn acrylic_dark() -> Self {
        Self {
            kind: BackdropMaterialKind::Acrylic,
            blur_radius_px: 12.0,
            saturation: 1.04,
            tint_rgba: [0.12, 0.15, 0.20, 1.0],
            opacity: 0.82,
        }
    }

    /// Opaque semantic fallback for dark surfaces when transparency is reduced.
    pub const fn opaque_dark() -> Self {
        Self {
            kind: BackdropMaterialKind::Acrylic,
            blur_radius_px: 0.0,
            saturation: 1.0,
            tint_rgba: [0.12, 0.15, 0.20, 1.0],
            opacity: 1.0,
        }
    }

    /// Opaque semantic fallback for light surfaces when transparency is reduced.
    pub const fn opaque_light() -> Self {
        Self {
            kind: BackdropMaterialKind::Acrylic,
            blur_radius_px: 0.0,
            saturation: 1.0,
            tint_rgba: [0.91, 0.94, 0.98, 1.0],
            opacity: 1.0,
        }
    }

    /// Quiet Mica for persistent desktop chrome with only gentle background diffusion.
    pub const fn mica() -> Self {
        Self {
            kind: BackdropMaterialKind::Mica,
            blur_radius_px: 8.0,
            saturation: 1.0,
            tint_rgba: [0.78, 0.82, 0.90, 1.0],
            opacity: 0.86,
        }
    }

    /// Reserved for exceptional transient surfaces; intentionally not the default.
    pub const fn frosted_glass() -> Self {
        Self {
            kind: BackdropMaterialKind::FrostedGlass,
            blur_radius_px: 16.0,
            saturation: 1.0,
            tint_rgba: [0.90, 0.93, 0.98, 1.0],
            opacity: 0.84,
        }
    }

    /// Builds a custom material while constraining values to safe shader ranges.
    pub fn new(
        kind: BackdropMaterialKind,
        blur_radius_px: f32,
        saturation: f32,
        tint_rgba: [f32; 4],
        opacity: f32,
    ) -> Self {
        let finite_or = |value: f32, fallback: f32| {
            if value.is_finite() { value } else { fallback }
        };
        Self {
            kind,
            blur_radius_px: finite_or(blur_radius_px, 12.0).clamp(0.0, 48.0),
            saturation: finite_or(saturation, 1.0).clamp(0.0, 1.5),
            tint_rgba: tint_rgba.map(|channel| finite_or(channel, 1.0).clamp(0.0, 1.0)),
            opacity: finite_or(opacity, 0.78).clamp(0.0, 1.0),
        }
    }

    pub const fn kind(self) -> BackdropMaterialKind {
        self.kind
    }
    pub const fn blur_radius_px(self) -> f32 {
        self.blur_radius_px
    }
    pub const fn saturation(self) -> f32 {
        self.saturation
    }
    pub const fn tint_rgba(self) -> [f32; 4] {
        self.tint_rgba
    }
    pub const fn opacity(self) -> f32 {
        self.opacity
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gles/backdrop/material_tests.rs"]
mod tests;
