// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Fluent glyphs of the Quick Settings sliders, as GPU textures over the panel
//! so they follow its animation (same approach as `quick_tiles.rs`). The
//! glyph follows the real state: the speaker changes with level and mute, the
//! sun with brightness.

use aurea_desktop_api::desktop::DockPresentationRect;
use aurea_desktop_api::desktop_interaction::quick_sliders_layout::icon_rect;
use aurea_desktop_api::desktop_interaction::quick_tiles_layout::{
    REFERENCE_HEIGHT, REFERENCE_WIDTH,
};
use aurea_desktop_api::desktop_interaction::{QuickSlider, QuickSliderState};
use aurea_human_interfaces::SymbolName;

use super::notifications::Pass;
use super::*;

fn symbol(slider: QuickSlider, state: QuickSliderState) -> SymbolName {
    match slider {
        QuickSlider::Brightness if state.percent < 50 => SymbolName::DisplayBrightnessLow,
        QuickSlider::Brightness => SymbolName::DisplayBrightness,
        QuickSlider::Volume if state.muted || state.percent == 0 => SymbolName::AudioVolumeMute,
        QuickSlider::Volume if state.percent < 50 => SymbolName::AudioVolumeLow,
        QuickSlider::Volume => SymbolName::AudioVolume,
    }
}

impl SmithayDrmOutput {
    /// Draws the slider glyphs over a Quick Settings panel placed at
    /// `location` / `size` (physical pixels, already animated).
    pub(in crate::drm::smithay_output) fn prepare_quick_slider_icons(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        location: (f64, f64),
        size: (i32, i32),
        opacity: f32,
        scale: f64,
        elements: &mut Vec<AureaGlesRenderElement>,
    ) -> Result<(), String> {
        let theme = scene.context_menu_theme();
        let sliders = scene.quick_sliders();
        let mut pass = Pass {
            renderer,
            theme,
            scale,
            elements,
        };
        let (width, height) = (f64::from(size.0) / scale, f64::from(size.1) / scale);
        for slider in QuickSlider::ALL {
            let (Some(state), Some(icon)) = (sliders.state(slider), icon_rect(&sliders, slider))
            else {
                continue;
            };
            let rect = DockPresentationRect {
                x: (location.0 / scale + width * f64::from(icon.x / REFERENCE_WIDTH)) as f32,
                y: (location.1 / scale + height * f64::from(icon.y / REFERENCE_HEIGHT)) as f32,
                width: (width * f64::from(icon.width / REFERENCE_WIDTH)) as f32,
                height: (height * f64::from(icon.height / REFERENCE_HEIGHT)) as f32,
            };
            let glyph_opacity = if slider == QuickSlider::Volume && state.muted {
                opacity * 0.6
            } else {
                opacity
            };
            self.push_symbol(
                &mut pass,
                symbol(slider, state),
                rect,
                1.0,
                theme,
                glyph_opacity,
            )?;
        }
        Ok(())
    }
}
