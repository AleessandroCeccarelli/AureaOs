// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/gles/backdrop/material.rs.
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
