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
    /// Balanced Fluent-like Acrylic for Launcher, Dock and Quick Settings.
    pub const fn acrylic() -> Self {
        Self {
            kind: BackdropMaterialKind::Acrylic,
            blur_radius_px: 18.0,
            saturation: 1.12,
            tint_rgba: [0.82, 0.88, 0.96, 1.0],
            opacity: 0.72,
        }
    }

    /// Quiet desktop material with a restrained blur and opaque tint.
    pub const fn mica() -> Self {
        Self {
            kind: BackdropMaterialKind::Mica,
            blur_radius_px: 10.0,
            saturation: 1.0,
            tint_rgba: [0.78, 0.82, 0.90, 1.0],
            opacity: 0.84,
        }
    }

    /// More opaque, strongly blurred material for modal/transient surfaces.
    pub const fn frosted_glass() -> Self {
        Self {
            kind: BackdropMaterialKind::FrostedGlass,
            blur_radius_px: 26.0,
            saturation: 0.92,
            tint_rgba: [0.90, 0.93, 0.98, 1.0],
            opacity: 0.80,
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
            blur_radius_px: finite_or(blur_radius_px, 18.0).clamp(0.0, 64.0),
            saturation: finite_or(saturation, 1.0).clamp(0.0, 1.5),
            tint_rgba: tint_rgba.map(|channel| finite_or(channel, 1.0).clamp(0.0, 1.0)),
            opacity: finite_or(opacity, 0.72).clamp(0.0, 1.0),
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
mod tests {
    use super::{BackdropMaterial, BackdropMaterialKind};

    #[test]
    fn presets_keep_distinct_visual_profiles() {
        let acrylic = BackdropMaterial::acrylic();
        let mica = BackdropMaterial::mica();
        let glass = BackdropMaterial::frosted_glass();

        assert_eq!(acrylic.kind(), BackdropMaterialKind::Acrylic);
        assert_eq!(mica.kind(), BackdropMaterialKind::Mica);
        assert_eq!(glass.kind(), BackdropMaterialKind::FrostedGlass);
        assert!(glass.blur_radius_px() > acrylic.blur_radius_px());
        assert!(acrylic.blur_radius_px() > mica.blur_radius_px());
        assert!(mica.opacity() > acrylic.opacity());
        assert!(glass.saturation() < 1.0);
    }

    #[test]
    fn custom_material_clamps_every_shader_input() {
        let material = BackdropMaterial::new(
            BackdropMaterialKind::Acrylic,
            10_000.0,
            -20.0,
            [2.0, -1.0, f32::NAN, f32::INFINITY],
            4.0,
        );

        assert_eq!(material.blur_radius_px(), 64.0);
        assert_eq!(material.saturation(), 0.0);
        assert_eq!(material.tint_rgba(), [1.0, 0.0, 1.0, 1.0]);
        assert_eq!(material.opacity(), 1.0);
    }

    #[test]
    fn non_finite_scalar_inputs_fall_back_to_safe_defaults() {
        let material = BackdropMaterial::new(
            BackdropMaterialKind::Mica,
            f32::NAN,
            f32::INFINITY,
            [f32::NEG_INFINITY, f32::NAN, 0.5, 0.25],
            f32::NAN,
        );

        assert_eq!(material.blur_radius_px(), 18.0);
        assert_eq!(material.saturation(), 1.0);
        assert_eq!(material.tint_rgba(), [1.0, 1.0, 0.5, 0.25]);
        assert_eq!(material.opacity(), 0.72);
    }

    #[test]
    fn material_validation_survives_large_deterministic_input_sweep() {
        for index in 0..100_000_u32 {
            let value = index as f32 - 50_000.0;
            let material = BackdropMaterial::new(
                BackdropMaterialKind::Acrylic,
                value,
                value / 10.0,
                [value, -value, value / 2.0, 1.0 - value],
                value / 100.0,
            );

            assert!((0.0..=64.0).contains(&material.blur_radius_px()));
            assert!((0.0..=1.5).contains(&material.saturation()));
            assert!(material.tint_rgba().iter().all(|v| (0.0..=1.0).contains(v)));
            assert!((0.0..=1.0).contains(&material.opacity()));
        }
    }
}
