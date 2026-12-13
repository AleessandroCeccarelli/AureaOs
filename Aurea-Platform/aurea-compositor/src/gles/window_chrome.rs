// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! GLES presentation for shared window caption bars and their Fluent-shaped controls.

use std::collections::HashMap;

use smithay::backend::{
    allocator::Fourcc,
    renderer::{
        element::{
            Kind,
            texture::{TextureBuffer, TextureRenderElement},
        },
        gles::{GlesRenderer, GlesTexture},
    },
};
use smithay::utils::Transform;
use unicode_segmentation::UnicodeSegmentation;

use aurea_desktop_api::{appearance::{ColorScheme, SemanticColorRole}, window_style::WindowSurfaceStyle};
use aurea_human_interfaces::resolve_color;

use crate::{desktop::DesktopTheme, render::RenderScene};

const MAX_CACHED_WINDOW_TITLES: usize = 128;

/// Renderer-local caption materials. All textures belong to one EGL context.
#[derive(Default)]
pub struct GlesWindowChromeCache {
    background: Option<TextureBuffer<GlesTexture>>,
    border: Option<TextureBuffer<GlesTexture>>,
    hover: Option<TextureBuffer<GlesTexture>>,
    active_scheme: Option<ColorScheme>,
    active_surface_style: Option<WindowSurfaceStyle>,
    minimize: Option<TextureBuffer<GlesTexture>>,
    maximize: Option<TextureBuffer<GlesTexture>>,
    restore: Option<TextureBuffer<GlesTexture>>,
    close: Option<TextureBuffer<GlesTexture>>,
    titles: HashMap<String, TextureBuffer<GlesTexture>>,
}

impl GlesWindowChromeCache {
    fn icon_pixels(kind: u8, color: [u8; 3]) -> Vec<u8> {
        let mut pixels = vec![0_u8; 24 * 24 * 4];
        let mut put = |x: usize, y: usize| {
            let offset = (y * 24 + x) * 4;
            pixels[offset..offset + 4].copy_from_slice(&[color[0], color[1], color[2], 255]);
        };
        match kind {
            0 => {
                for x in 6..18 {
                    put(x, 17);
                }
            }
            1 => {
                for x in 5..19 {
                    put(x, 5);
                    put(x, 18);
                }
                for y in 5..19 {
                    put(5, y);
                    put(18, y);
                }
            }
            2 => {
                for i in 6..18 {
                    put(i, i);
                    put(23 - i, i);
                }
            }
            _ => {
                // Two offset outlines communicate the Restore action.
                for x in 7..18 {
                    put(x, 6);
                    put(x, 16);
                }
                for y in 6..17 {
                    put(7, y);
                    put(17, y);
                }
                for x in 10..21 {
                    put(x, 9);
                    put(x, 19);
                }
                for y in 9..20 {
                    put(10, y);
                    put(20, y);
                }
            }
        }
        pixels
    }

    fn ensure(
        &mut self,
        renderer: &mut GlesRenderer,
        scheme: ColorScheme,
        style: WindowSurfaceStyle,
    ) -> Result<(), String> {
        if self.active_scheme != Some(scheme) || self.active_surface_style != Some(style) {
            self.background = None;
            self.border = None;
            self.hover = None;
            self.minimize = None;
            self.maximize = None;
            self.restore = None;
            self.close = None;
            self.titles.clear();
            self.active_scheme = Some(scheme);
            self.active_surface_style = Some(style);
        }

        let surface = resolve_color(style.surface_color, scheme)
            .ok_or_else(|| format!("Missing canonical {:?} window surface token", style.surface_color))?;
        let foreground = resolve_color(SemanticColorRole::PrimaryText, scheme)
            .ok_or_else(|| "Missing canonical primary text token".to_owned())?;
        let border = resolve_color(style.border_color, scheme)
            .ok_or_else(|| format!("Missing canonical {:?} window border token", style.border_color))?;
        let accent = resolve_color(SemanticColorRole::SoftAccent, scheme)
            .ok_or_else(|| "Missing canonical soft accent token".to_owned())?;

        if self.background.is_none() {
            self.background = Some(
                TextureBuffer::from_memory(
                    renderer,
                    &[surface.red, surface.green, surface.blue, surface.alpha],
                    Fourcc::Abgr8888,
                    (1, 1),
                    false,
                    1,
                    Transform::Normal,
                    None,
                )
                .map_err(|error| format!("Window caption background upload failed: {error}"))?,
            );
        }
        if self.border.is_none() {
            self.border = Some(
                TextureBuffer::from_memory(
                    renderer,
                    &[border.red, border.green, border.blue, border.alpha],
                    Fourcc::Abgr8888,
                    (1, 1),
                    false,
                    1,
                    Transform::Normal,
                    None,
                )
                .map_err(|error| format!("Window caption border upload failed: {error}"))?,
            );
        }
        if self.hover.is_none() {
            let accent =
                resolve_color_token("--aurea-accent-soft", scheme).unwrap_or_else(
                    || match scheme {
                        ColorScheme::Light => aurea_human_interfaces::RgbaColor {
                            red: 0,
                            green: 120,
                            blue: 212,
                            alpha: 31,
                        },
                        ColorScheme::Dark => aurea_human_interfaces::RgbaColor {
                            red: 96,
                            green: 205,
                            blue: 255,
                            alpha: 36,
                        },
                    },
                );
            self.hover = Some(
                TextureBuffer::from_memory(
                    renderer,
                    &[accent.red, accent.green, accent.blue, accent.alpha],
                    Fourcc::Abgr8888,
                    (1, 1),
                    false,
                    1,
                    Transform::Normal,
                    None,
                )
                .map_err(|error| format!("Window caption hover upload failed: {error}"))?,
            );
        }
        for (slot, kind) in [
            (&mut self.minimize, 0),
            (&mut self.maximize, 1),
            (&mut self.restore, 3),
            (&mut self.close, 2),
        ] {
            if slot.is_none() {
                slot.replace(
                    TextureBuffer::from_memory(
                        renderer,
                        &Self::icon_pixels(
                            kind,
                            [foreground.red, foreground.green, foreground.blue],
                        ),
                        Fourcc::Abgr8888,
                        (24, 24),
                        false,
                        1,
                        Transform::Normal,
                        None,
                    )
                    .map_err(|error| format!("Window caption icon upload failed: {error}"))?,
                );
            }
        }
        Ok(())
    }

    /// Composes a restrained title strip and the three standard caption controls.
    pub fn render_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        output_origin: (i32, i32),
        output_scale: f64,
    ) -> Result<Vec<TextureRenderElement<GlesTexture>>, String> {
        if !output_scale.is_finite() || output_scale <= 0.0 {
            return Ok(Vec::new());
        }
        if scene.window_chrome().is_empty() {
            return Ok(Vec::new());
        }
        let scheme = match scene.context_menu_theme() {
            DesktopTheme::Light => ColorScheme::Light,
            DesktopTheme::Dark => ColorScheme::Dark,
        };
        let style = scene.window_style().surface;
        self.ensure(renderer, scheme, style)?;
        let foreground = resolve_color(SemanticColorRole::PrimaryText, scheme)
            .ok_or_else(|| "Missing canonical primary text token".to_owned())?;
        let border = self.border.as_ref().expect("caption border prepared");
        let hover = self.hover.as_ref().expect("caption hover prepared");
        let background = self
            .background
            .as_ref()
            .expect("caption background prepared");
        // One canonical left-to-right order, shared with pointer hit testing.
        let icons = [
            self.close.as_ref().expect("close icon prepared"),
            self.minimize.as_ref().expect("minimize icon prepared"),
        ];
        let mut elements = Vec::with_capacity(scene.window_chrome().len() * 5);
        for window in scene.window_chrome() {
            if window.size.w < aurea_desktop_api::window_chrome::CAPTION_CONTROLS_WIDTH as i32
                || window.size.h < aurea_desktop_api::window_chrome::CAPTION_HEIGHT as i32
            {
                continue;
            }
            let x = window.location.x.saturating_sub(output_origin.0);
            let y = window.location.y.saturating_sub(output_origin.1);
            let height = (aurea_desktop_api::window_chrome::CAPTION_HEIGHT as i32).min(window.size.h);
            elements.push(TextureRenderElement::from_texture_buffer(
                (f64::from(x), f64::from(y)),
                background,
                Some(1.0),
                None,
                Some((window.size.w, height).into()),
                Kind::Unspecified,
            ));

            elements.push(TextureRenderElement::from_texture_buffer(
                (f64::from(x), f64::from(y + height - 1)),
                border,
                Some(1.0),
                None,
                Some((window.size.w, 1).into()),
                Kind::Unspecified,
            ));

            let title = window.title.trim();
            if !title.is_empty() {
                // #MaiSpezzareLeParole: il limite del titolo rispetta i
                // grapheme cluster, così accenti ed emoji composte restano interi.
                let cache_key = title.graphemes(true).take(256).collect::<String>();
                if !self.titles.contains_key(&cache_key)
                    && self.titles.len() < MAX_CACHED_WINDOW_TITLES
                {
                    let mut pixels = vec![0_u8; 320 * 36 * 4];
                    crate::render::text::draw_ui_text(
                        &mut pixels,
                        320,
                        36,
                        &cache_key,
                        0,
                        23,
                        13.0,
                        [foreground.red, foreground.green, foreground.blue],
                    )?;
                    let texture = TextureBuffer::from_memory(
                        renderer,
                        &pixels,
                        Fourcc::Abgr8888,
                        (320, 36),
                        false,
                        1,
                        Transform::Normal,
                        None,
                    )
                    .map_err(|error| format!("Window title upload failed: {error}"))?;
                    self.titles.insert(cache_key.clone(), texture);
                }
                let title_width = window.size.w.saturating_sub(170).clamp(0, 320);
                if title_width > 0
                    && let Some(texture) = self.titles.get(&cache_key)
                {
                    elements.push(TextureRenderElement::from_texture_buffer(
                        (f64::from(x + 152), f64::from(y)),
                        texture,
                        Some(1.0),
                        None,
                        Some((title_width, height).into()),
                        Kind::Unspecified,
                    ));
                }
            }

            let button_width = aurea_desktop_api::window_chrome::CAPTION_CONTROL_WIDTH as i32;
            if let Some(action) = window.hovered_control {
                let index = match action {
                    aurea_desktop_api::window_chrome::WindowCaptionAction::Close => 0,
                    aurea_desktop_api::window_chrome::WindowCaptionAction::Minimize => 1,
                    aurea_desktop_api::window_chrome::WindowCaptionAction::ToggleMaximize => 2,
                };
                elements.push(TextureRenderElement::from_texture_buffer(
                    (f64::from(x + button_width * index), f64::from(y)),
                    hover,
                    Some(1.0),
                    None,
                    Some((button_width, height).into()),
                    Kind::Unspecified,
                ));
            }
            for (index, icon) in icons.iter().enumerate() {
                let left = button_width * index as i32;
                let icon_left = left + (button_width - 24) / 2;
                let icon_top = (height - 24) / 2;
                elements.push(TextureRenderElement::from_texture_buffer(
                    (f64::from(x + icon_left), f64::from(y + icon_top)),
                    icon,
                    Some(1.0),
                    None,
                    Some((24, 24).into()),
                    Kind::Unspecified,
                ));
            }
            let maximize_icon = if window.maximized {
                self.restore.as_ref().expect("restore icon prepared")
            } else {
                self.maximize.as_ref().expect("maximize icon prepared")
            };
            let maximize_left = button_width * 2 + (button_width - 24) / 2;
            let icon_top = (height - 24) / 2;
            elements.push(TextureRenderElement::from_texture_buffer(
                (f64::from(x + maximize_left), f64::from(y + icon_top)),
                maximize_icon,
                Some(1.0),
                None,
                Some((24, 24).into()),
                Kind::Unspecified,
            ));
        }
        Ok(elements)
    }

    /// Releases caption textures before the owning EGL context is destroyed.
    pub fn clear(&mut self) {
        self.background = None;
        self.border = None;
        self.hover = None;
        self.active_scheme = None;
        self.active_surface_style = None;
        self.minimize = None;
        self.maximize = None;
        self.restore = None;
        self.close = None;
        self.titles.clear();
    }
}
