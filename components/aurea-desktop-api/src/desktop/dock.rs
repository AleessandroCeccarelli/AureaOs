// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Technology-independent Dock presentation data shared by the shell and compositor.

/// User-selected policy controlling when the Dock is visible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DockPresentationMode {
    /// Retract the Dock while an application occupies the complete output.
    #[default]
    Intelligent,
    /// Keep the Dock visible above fullscreen applications.
    AlwaysVisible,
    /// Reveal the Dock only while the pointer or keyboard requests it.
    AutoHide,
}

/// Output-local logical rectangle used by Dock presentation and hit testing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockPresentationRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl DockPresentationRect {
    /// Returns whether a logical point lies inside this rectangle.
    pub fn contains(self, point: (f32, f32)) -> bool {
        point.0 >= self.x
            && point.1 >= self.y
            && point.0 < self.x + self.width
            && point.1 < self.y + self.height
    }

    /// Rejects non-finite, negative-origin and empty geometry.
    pub fn is_valid(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
            && self.x >= 0.0
            && self.y >= 0.0
            && self.width > 0.0
            && self.height > 0.0
    }
}

/// Immutable, renderer-independent description of one Dock frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockPresentation {
    pub visible: bool,
    pub mode: DockPresentationMode,
    pub surface: DockPresentationRect,
    pub launcher_mark: DockPresentationRect,
    pub surface_rgb: [u8; 3],
    pub surface_opacity: f32,
    pub border_rgb: [u8; 3],
    pub text_rgb: [u8; 3],
    pub corner_radius: f32,
}

impl DockPresentation {
    /// Validates geometry and material values before they reach a renderer.
    pub fn is_valid(self, output_size: (f32, f32)) -> bool {
        let (width, height) = output_size;
        width.is_finite()
            && height.is_finite()
            && width > 0.0
            && height > 0.0
            && self.surface.is_valid()
            && self.launcher_mark.is_valid()
            && self.surface.x + self.surface.width <= width
            && self.surface.y + self.surface.height <= height
            && self.launcher_mark.x + self.launcher_mark.width <= width
            && self.launcher_mark.y + self.launcher_mark.height <= height
            && self.surface_opacity.is_finite()
            && (0.0..=1.0).contains(&self.surface_opacity)
            && self.corner_radius.is_finite()
            && self.corner_radius >= 0.0
            && self.corner_radius <= self.surface.height.min(self.surface.width) / 2.0
    }

    /// Returns whether the Dock or its oversized launcher mark owns this point.
    pub fn contains_pointer(self, point: (f32, f32)) -> bool {
        self.visible
            && (self.surface.contains(point) || self.launcher_mark.contains(point))
    }
}

#[cfg(test)]
mod tests {
    use super::{DockPresentation, DockPresentationMode, DockPresentationRect};

    #[test]
    fn style_builds_geometry_for_each_output_size() {
        let style = super::DockPresentationStyle::default();
        let wide = style.presentation((1920.0, 1080.0), true).unwrap();
        assert_eq!(wide.surface.width, 1920.0);
        assert_eq!(wide.surface.y, 1000.0);
        assert_eq!(wide.launcher_mark.y, 990.0);
        assert!(wide.is_valid((1920.0, 1080.0)));

        let compact = style.presentation((1280.0, 720.0), false).unwrap();
        assert_eq!(compact.surface.width, 1280.0);
        assert!(!compact.visible);
        assert!(compact.is_valid((1280.0, 720.0)));
    }

    #[test]
    fn style_rejects_outputs_that_cannot_fit_the_dock() {
        let style = super::DockPresentationStyle::default();
        assert!(style.presentation((80.0, 600.0), true).is_none());
        assert!(style.presentation((1280.0, 80.0), true).is_none());
    }

    fn presentation() -> DockPresentation {
        DockPresentation {
            visible: true,
            mode: DockPresentationMode::Intelligent,
            surface: DockPresentationRect {
                x: 0.0,
                y: 1012.0,
                width: 1920.0,
                height: 68.0,
            },
            launcher_mark: DockPresentationRect {
                x: 20.0,
                y: 1002.0,
                width: 88.0,
                height: 88.0,
            },
            surface_rgb: [247, 250, 255],
            surface_opacity: 0.58,
            border_rgb: [255, 255, 255],
            text_rgb: [18, 26, 36],
            corner_radius: 22.0,
        }
    }

    #[test]
    fn valid_dock_presentation_fits_the_output() {
        assert!(presentation().is_valid((1920.0, 1080.0)));
    }

    #[test]
    fn invalid_geometry_and_material_are_rejected() {
        let mut dock = presentation();
        dock.surface_opacity = f32::NAN;
        assert!(!dock.is_valid((1920.0, 1080.0)));

        let mut dock = presentation();
        dock.launcher_mark.y = -1.0;
        assert!(!dock.is_valid((1920.0, 1080.0)));
    }

    #[test]
    fn pointer_target_includes_the_oversized_launcher_mark() {
        let dock = presentation();
        assert!(dock.contains_pointer((24.0, 1006.0)));
        assert!(dock.contains_pointer((24.0, 1030.0)));
    }

    #[test]
    fn hidden_dock_does_not_claim_pointer_space() {
        let mut dock = presentation();
        dock.visible = false;
        assert!(!dock.contains_pointer((24.0, 1030.0)));
    }
}


/// Theme-aware Dock material and sizing preferences published by the shell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockPresentationStyle {
    pub mode: DockPresentationMode,
    pub surface_rgb: [u8; 3],
    pub surface_opacity: f32,
    pub border_rgb: [u8; 3],
    pub text_rgb: [u8; 3],
    pub corner_radius: f32,
    pub surface_height: f32,
    pub launcher_mark_size: f32,
    pub launcher_mark_overhang: f32,
    pub bottom_inset: f32,
}

impl Default for DockPresentationStyle {
    fn default() -> Self {
        Self {
            mode: DockPresentationMode::Intelligent,
            surface_rgb: [247, 250, 255],
            surface_opacity: 0.58,
            border_rgb: [255, 255, 255],
            text_rgb: [18, 26, 36],
            corner_radius: 22.0,
            surface_height: 68.0,
            launcher_mark_size: 88.0,
            launcher_mark_overhang: 10.0,
            bottom_inset: 12.0,
        }
    }
}

impl DockPresentationStyle {
    /// Builds output-local logical geometry from this style.
    ///
    /// Visibility is supplied by the compositor, which owns fullscreen and
    /// pointer state. The API deliberately does not infer those conditions.
    pub fn presentation(self, output_size: (f32, f32), visible: bool) -> Option<DockPresentation> {
        if !self.is_valid() {
            return None;
        }

        let (width, height) = output_size;
        if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
            return None;
        }

        let surface_y = height - self.bottom_inset - self.surface_height;
        let mark_y = surface_y - self.launcher_mark_overhang;
        let mark_x = 20.0_f32.min((width - self.launcher_mark_size).max(0.0));
        let surface = DockPresentation {
            visible,
            mode: self.mode,
            surface: DockPresentationRect {
                x: 0.0,
                y: surface_y,
                width,
                height: self.surface_height,
            },
            launcher_mark: DockPresentationRect {
                x: mark_x,
                y: mark_y,
                width: self.launcher_mark_size,
                height: self.launcher_mark_size,
            },
            surface_rgb: self.surface_rgb,
            surface_opacity: self.surface_opacity,
            border_rgb: self.border_rgb,
            text_rgb: self.text_rgb,
            corner_radius: self.corner_radius.min(self.surface_height.min(width) / 2.0),
        };

        presentation.is_valid(output_size).then_some(presentation)
    }

    pub fn is_valid(self) -> bool {
        self.surface_opacity.is_finite()
            && (0.0..=1.0).contains(&self.surface_opacity)
            && self.corner_radius.is_finite()
            && self.corner_radius >= 0.0
            && self.surface_height.is_finite()
            && self.surface_height > 0.0
            && self.launcher_mark_size.is_finite()
            && self.launcher_mark_size > 0.0
            && self.launcher_mark_overhang.is_finite()
            && self.launcher_mark_overhang >= 0.0
            && self.bottom_inset.is_finite()
            && self.bottom_inset >= 0.0
    }
}

/// Thread-safe shell-to-compositor channel for live Dock appearance preferences.
#[derive(Clone, Debug, Default)]
pub struct DockPresentationController {
    style: std::sync::Arc<std::sync::RwLock<DockPresentationStyle>>,
    launcher_open: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl DockPresentationController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_style(&self, style: DockPresentationStyle) -> bool {
        if !style.is_valid() {
            return false;
        }
        *self.style.write().unwrap_or_else(std::sync::PoisonError::into_inner) = style;
        true
    }

    pub fn style(&self) -> DockPresentationStyle {
        *self.style.read().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Publishes whether the shell-owned application Launcher is open.
    pub fn set_launcher_open(&self, open: bool) {
        self.launcher_open.store(open, std::sync::atomic::Ordering::Release);
    }

    /// Returns the latest Launcher visibility published by the shell.
    pub fn launcher_open(&self) -> bool {
        self.launcher_open.load(std::sync::atomic::Ordering::Acquire)
    }
}
