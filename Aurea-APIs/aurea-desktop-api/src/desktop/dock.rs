// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Technology-independent Dock presentation data shared by the shell and compositor.

use crate::appearance::MotionStyle;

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

/// Fixed System Area controls. These are navigation targets into System Settings,
/// not standalone popovers or service applications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DockSystemControl {
    Volume,
    Network,
    Bluetooth,
    Clock,
}

impl DockSystemControl {
    /// Maps each fixed Dock control to its destination in the unified Settings surface.
    pub const fn settings_section(self) -> crate::desktop_interaction::SettingsSection {
        use crate::desktop_interaction::SettingsSection;
        match self {
            Self::Volume => SettingsSection::Sound,
            Self::Network => SettingsSection::Network,
            Self::Bluetooth => SettingsSection::BluetoothDevices,
            Self::Clock => SettingsSection::General,
        }
    }

    const fn slot_offset(self) -> f32 {
        match self {
            Self::Volume => 20.0,
            Self::Network => 66.0,
            Self::Bluetooth => 112.0,
            Self::Clock => 166.0,
        }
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
    /// Number of retained clipboard entries; zero means no Dock affordance.
    pub clipboard_history_count: u16,
}

impl DockPresentation {
    /// Badge geometry in the free slot immediately left of the unified
    /// Volume/Network/Bluetooth control target. It never overlaps that target.
    pub fn clipboard_history_badge_rect(self) -> Option<DockPresentationRect> {
        if !self.visible || self.clipboard_history_count == 0 {
            return None;
        }
        let volume_hit = self.system_control_hit_rect(DockSystemControl::Volume);
        let width = 22.0;
        let height = 18.0;
        let gap = 6.0;
        Some(DockPresentationRect {
            x: volume_hit.x - gap - width,
            y: self.surface.y + (self.surface.height - height) / 2.0,
            width,
            height,
        })
    }

    /// Canonical hit target for the first pinned application, Aurea Terminal.
    ///
    /// The shell renderer and compositor input path both consume this geometry;
    /// neither side may maintain a separate pixel offset for the same control.
    pub fn terminal_icon_rect(self) -> DockPresentationRect {
        const LEFT_INSET: f32 = 112.0;
        const ICON_SIZE: f32 = 26.0;
        DockPresentationRect {
            x: LEFT_INSET,
            y: self.surface.y + (self.surface.height - ICON_SIZE) / 2.0,
            width: ICON_SIZE,
            height: ICON_SIZE,
        }
    }

    /// Canonical glyph geometry for a fixed System Area control.
    pub fn system_control_icon_rect(self, control: DockSystemControl) -> DockPresentationRect {
        const RIGHT_RESERVED: f32 = 282.0;
        const ICON_SIZE: f32 = 20.0;
        DockPresentationRect {
            x: self.surface.x + self.surface.width - RIGHT_RESERVED + control.slot_offset(),
            y: self.surface.y + (self.surface.height - ICON_SIZE) / 2.0,
            width: ICON_SIZE,
            height: ICON_SIZE,
        }
    }

    /// Accessible pointer target surrounding a System Area glyph.
    ///
    /// The hit target is deliberately larger than the artwork and remains
    /// anchored to the same fixed right-side reservation.
    pub fn system_control_hit_rect(self, control: DockSystemControl) -> DockPresentationRect {
        const HIT_SIZE: f32 = 40.0;
        let icon = self.system_control_icon_rect(control);
        DockPresentationRect {
            x: icon.x + (icon.width - HIT_SIZE) / 2.0,
            y: self.surface.y + (self.surface.height - HIT_SIZE) / 2.0,
            width: HIT_SIZE,
            height: HIT_SIZE,
        }
    }

    /// Canonical output-local target for a running application in the center zone.
    ///
    /// The left 208 logical pixels and right 282 logical pixels are reserved
    /// before the center is laid out. Running entries are centered when they
    /// fit; oversized content is clipped to the center viewport and translated
    /// by the caller-supplied, non-negative scroll offset.
    pub fn running_application_icon_rect(
        self,
        index: usize,
        count: usize,
        scroll_offset: f32,
    ) -> Option<DockPresentationRect> {
        const LEFT_RESERVED: f32 = 208.0;
        // Reserve the Clipboard badge slot before the fixed System Area.
        const RIGHT_RESERVED: f32 = 300.0;
        const ICON_SIZE: f32 = 40.0;
        const ICON_GAP: f32 = 16.0;

        if count == 0 || !scroll_offset.is_finite() || scroll_offset < 0.0 || index >= count {
            return None;
        }
        let center_left = self.surface.x + LEFT_RESERVED;
        let center_right = self.surface.x + self.surface.width - RIGHT_RESERVED;
        let center_width = center_right - center_left;
        if !center_width.is_finite() || center_width <= 0.0 {
            return None;
        }
        let content_width = count as f32 * ICON_SIZE + count.saturating_sub(1) as f32 * ICON_GAP;
        if !content_width.is_finite() {
            return None;
        }
        let max_scroll = (content_width - center_width).max(0.0);
        let scroll = scroll_offset.min(max_scroll);
        let origin = if content_width <= center_width {
            center_left + (center_width - content_width) / 2.0
        } else {
            center_left - scroll
        };
        let x = origin + index as f32 * (ICON_SIZE + ICON_GAP);
        let rect = DockPresentationRect {
            x,
            y: self.surface.y + (self.surface.height - ICON_SIZE) / 2.0,
            width: ICON_SIZE,
            height: ICON_SIZE,
        };
        let viewport = DockPresentationRect {
            x: center_left,
            y: self.surface.y,
            width: center_width,
            height: self.surface.height,
        };
        (rect.x >= viewport.x && rect.x + rect.width <= viewport.x + viewport.width).then_some(rect)
    }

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
        self.visible && (self.surface.contains(point) || self.launcher_mark.contains(point))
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
        assert_eq!(wide.launcher_mark.x, 18.0);
        assert!(wide.launcher_mark.x + wide.launcher_mark.width < wide.terminal_icon_rect().x);
        assert_eq!(wide.surface.y - wide.launcher_mark.y, 10.0);
        assert_eq!(
            wide.launcher_mark.y + wide.launcher_mark.height
                - (wide.surface.y + wide.surface.height),
            10.0
        );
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
                y: 1000.0,
                width: 1920.0,
                height: 68.0,
            },
            launcher_mark: DockPresentationRect {
                x: 18.0,
                y: 990.0,
                width: 88.0,
                height: 88.0,
            },
            surface_rgb: [243, 243, 243],
            surface_opacity: 0.78,
            border_rgb: [255, 255, 255],
            text_rgb: [26, 26, 26],
            corner_radius: 12.0,
            clipboard_history_count: 0,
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
    fn terminal_icon_hit_target_is_canonical_and_inside_the_dock_surface() {
        let mut dock = presentation();
        let icon = dock.terminal_icon_rect();
        assert_eq!(icon.x, 112.0);
        assert_eq!(icon.width, 26.0);
        assert_eq!(icon.height, 26.0);
        assert_eq!(icon.y, dock.surface.y + (dock.surface.height - 26.0) / 2.0);
        assert!(
            dock.surface
                .contains((icon.x + icon.width / 2.0, icon.y + icon.height / 2.0))
        );
        assert!(dock.is_valid((1920.0, 1080.0)));
        assert_eq!(dock.clipboard_history_badge_rect(), None);
        dock.clipboard_history_count = 4;
        let badge = dock.clipboard_history_badge_rect().unwrap();
        let quick_controls = dock.system_control_hit_rect(super::DockSystemControl::Volume);
        assert!(
            dock.surface
                .contains((badge.x + badge.width / 2.0, badge.y + badge.height / 2.0))
        );
        assert!(badge.x + badge.width <= quick_controls.x);
        assert!(badge.x < quick_controls.x);
        assert_eq!(quick_controls.x - (badge.x + badge.width), 6.0);
        let center_right = dock.surface.x + dock.surface.width - 282.0;
        assert!(
            badge.x >= center_right,
            "badge must stay outside the running-app viewport"
        );
    }

    #[test]
    fn system_area_controls_have_fixed_non_overlapping_targets_and_settings_destinations() {
        use super::DockSystemControl as Control;
        use crate::desktop_interaction::SettingsSection;

        let dock = presentation();
        let controls = [
            Control::Volume,
            Control::Network,
            Control::Bluetooth,
            Control::Clock,
        ];
        let expected = [
            SettingsSection::Sound,
            SettingsSection::Network,
            SettingsSection::BluetoothDevices,
            SettingsSection::General,
        ];
        for (index, control) in controls.into_iter().enumerate() {
            let icon = dock.system_control_icon_rect(control);
            let hit = dock.system_control_hit_rect(control);
            assert_eq!(icon.width, 20.0);
            assert_eq!(icon.height, 20.0);
            assert_eq!(hit.width, 40.0);
            assert_eq!(hit.height, 40.0);
            assert!(hit.contains((icon.x + 10.0, icon.y + 10.0)));
            assert_eq!(control.settings_section(), expected[index]);
            assert!(hit.x >= dock.surface.width - 282.0);
            assert!(hit.x + hit.width <= dock.surface.width);
        }
        for pair in controls.windows(2) {
            let first = dock.system_control_hit_rect(pair[0]);
            let second = dock.system_control_hit_rect(pair[1]);
            assert!(first.x + first.width <= second.x);
        }
    }

    #[test]
    fn running_application_icons_are_larger_and_stay_inside_the_center_zone() {
        let dock = presentation();
        let icon = dock.running_application_icon_rect(0, 1, 0.0).unwrap();
        assert_eq!(icon.width, 40.0);
        assert!(icon.x >= 208.0);
        assert!(icon.x + icon.width <= dock.surface.width - 260.0);
        assert!(icon.x > dock.terminal_icon_rect().x);
    }

    #[test]
    fn running_application_overflow_scrolls_without_moving_fixed_zones() {
        let dock = presentation();
        let first = dock.running_application_icon_rect(4, 40, 0.0).unwrap();
        let after_scroll = dock.running_application_icon_rect(4, 40, 200.0).unwrap();
        assert_eq!(first.width, after_scroll.width);
        assert!(after_scroll.x < first.x);
        assert_eq!(dock.terminal_icon_rect().x, 112.0);
        assert_eq!(dock.launcher_mark.x, 18.0);
    }

    #[test]
    fn pointer_target_includes_the_oversized_launcher_mark() {
        let dock = presentation();
        assert!(dock.contains_pointer((960.0, 995.0)));
        assert!(dock.contains_pointer((960.0, 1075.0)));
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
            surface_rgb: [243, 243, 243],
            surface_opacity: 0.78,
            border_rgb: [255, 255, 255],
            text_rgb: [26, 26, 26],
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
        // The launcher mark is a fixed left anchor. Quick Launch begins at
        // x=112 logical px, leaving a small optical gap after the mark.
        const LAUNCHER_LEFT_INSET: f32 = 18.0;
        let mark_x = LAUNCHER_LEFT_INSET;
        if mark_x < 0.0 {
            return None;
        }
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
            clipboard_history_count: 0,
        };

        surface.is_valid(output_size).then_some(surface)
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

/// Immutable progress sampled from the Launcher transition clock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LauncherPresentation {
    /// Eased visibility, from fully hidden (0) to fully visible (1).
    pub progress: f32,
    /// Whether artwork must remain in the scene, including during closing.
    pub visible: bool,
    /// Whether the event loop must continue requesting animation frames.
    pub active: bool,
}

#[derive(Debug, Clone, Copy)]
struct LauncherTransition {
    from: f32,
    to: f32,
    started: std::time::Instant,
    duration: std::time::Duration,
    easing: [f32; 4],
}

impl Default for LauncherTransition {
    fn default() -> Self {
        Self {
            from: 0.0,
            to: 0.0,
            started: std::time::Instant::now(),
            duration: std::time::Duration::ZERO,
            easing: [0.2, 0.0, 0.0, 1.0],
        }
    }
}

impl LauncherTransition {
    fn sample(self, now: std::time::Instant) -> LauncherPresentation {
        let linear = if self.duration.is_zero() {
            1.0
        } else {
            (now.saturating_duration_since(self.started).as_secs_f32()
                / self.duration.as_secs_f32())
            .clamp(0.0, 1.0)
        };
        let eased = sample_cubic_bezier(linear, self.easing);
        let progress = (self.from + (self.to - self.from) * eased).clamp(0.0, 1.0);
        let active =
            !self.duration.is_zero() && linear < 1.0 && (self.to - self.from).abs() > f32::EPSILON;
        LauncherPresentation {
            progress,
            visible: progress > 0.001 || self.to > 0.0,
            active,
        }
    }

    fn set_open(
        &mut self,
        open: bool,
        now: std::time::Instant,
        entrance: MotionStyle,
        exit: MotionStyle,
    ) {
        let current = self.sample(now).progress;
        let target = if open { 1.0 } else { 0.0 };
        if (current - target).abs() <= f32::EPSILON {
            *self = Self {
                from: target,
                to: target,
                started: now,
                duration: std::time::Duration::ZERO,
                easing: if open { entrance.easing } else { exit.easing },
            };
            return;
        }
        if (self.to - target).abs() <= f32::EPSILON && self.sample(now).active {
            return;
        }
        let motion = if open { entrance } else { exit };
        *self = Self {
            from: current,
            to: target,
            started: now,
            duration: std::time::Duration::from_millis(u64::from(motion.duration_ms)),
            easing: motion.easing,
        };
    }
}

/// Sampled Dock motion state consumed by the compositor for one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockMotionPresentation {
    /// Opacity multiplier from fully hidden (0) to fully visible (1).
    pub progress: f32,
    /// Vertical displacement in logical pixels; positive values move down.
    pub offset_y: f32,
    /// Keep requesting frames while the transition is active.
    pub active: bool,
    /// Whether the Dock still contributes artwork, including during closing.
    pub visible: bool,
}

#[derive(Debug, Clone, Copy)]
struct DockTransition {
    from: f32,
    to: f32,
    started: std::time::Instant,
    duration: std::time::Duration,
    easing: [f32; 4],
}

impl Default for DockTransition {
    fn default() -> Self {
        Self {
            from: 1.0,
            to: 1.0,
            started: std::time::Instant::now(),
            duration: std::time::Duration::ZERO,
            easing: [0.2, 0.0, 0.0, 1.0],
        }
    }
}

impl DockTransition {
    const DISTANCE: f32 = 10.0;

    fn sample(self, now: std::time::Instant) -> DockMotionPresentation {
        let linear = if self.duration.is_zero() {
            1.0
        } else {
            (now.saturating_duration_since(self.started).as_secs_f32()
                / self.duration.as_secs_f32())
            .clamp(0.0, 1.0)
        };
        let eased = sample_cubic_bezier(linear, self.easing);
        let progress = (self.from + (self.to - self.from) * eased).clamp(0.0, 1.0);
        let active = !self.duration.is_zero() && linear < 1.0;
        DockMotionPresentation {
            progress,
            offset_y: (1.0 - progress) * Self::DISTANCE,
            active,
            visible: progress > 0.001 || self.to > 0.0,
        }
    }

    fn set_visible(
        &mut self,
        visible: bool,
        now: std::time::Instant,
        entrance: MotionStyle,
        exit: MotionStyle,
    ) {
        let current = self.sample(now).progress;
        let target = if visible { 1.0 } else { 0.0 };
        if (current - target).abs() <= f32::EPSILON {
            *self = Self {
                from: target,
                to: target,
                started: now,
                duration: std::time::Duration::ZERO,
                easing: if visible {
                    entrance.easing
                } else {
                    exit.easing
                },
            };
            return;
        }
        if (self.to - target).abs() <= f32::EPSILON && self.sample(now).active {
            return;
        }
        let motion = if visible { entrance } else { exit };
        *self = Self {
            from: current,
            to: target,
            started: now,
            duration: std::time::Duration::from_millis(u64::from(motion.duration_ms)),
            easing: motion.easing,
        };
    }
}

#[derive(Debug, Clone, Copy)]
struct MotionPolicy {
    entrance: MotionStyle,
    exit: MotionStyle,
}

impl Default for MotionPolicy {
    fn default() -> Self {
        // Bootstrap values are replaced by the Shell's resolved Human Interfaces
        // motion policy during runtime construction.
        Self {
            entrance: MotionStyle {
                duration_ms: 220,
                easing: [0.1, 0.9, 0.2, 1.0],
            },
            exit: MotionStyle {
                duration_ms: 120,
                easing: [0.7, 0.0, 1.0, 0.5],
            },
        }
    }
}

fn sample_cubic_bezier(progress: f32, curve: [f32; 4]) -> f32 {
    // Preserve exact endpoints: the iterative inversion below is approximate,
    // but completed transitions must settle at precisely 0.0 or 1.0.
    if progress <= 0.0 {
        return 0.0;
    }
    if progress >= 1.0 {
        return 1.0;
    }

    let [x1, y1, x2, y2] = curve;
    let coordinate = |t: f32, first: f32, second: f32| {
        let inverse = 1.0 - t;
        3.0 * inverse * inverse * t * first + 3.0 * inverse * t * t * second + t * t * t
    };
    let mut low = 0.0_f32;
    let mut high = 1.0_f32;
    for _ in 0..16 {
        let midpoint = (low + high) * 0.5;
        if coordinate(midpoint, x1, x2) < progress {
            low = midpoint;
        } else {
            high = midpoint;
        }
    }
    coordinate((low + high) * 0.5, y1, y2).clamp(0.0, 1.0)
}

/// Thread-safe shell-to-compositor channel for live Dock and Launcher presentation.
#[derive(Clone, Debug, Default)]
pub struct DockPresentationController {
    style: std::sync::Arc<std::sync::RwLock<DockPresentationStyle>>,
    launcher: std::sync::Arc<std::sync::Mutex<LauncherTransition>>,
    dock: std::sync::Arc<std::sync::Mutex<DockTransition>>,
    motion: std::sync::Arc<std::sync::RwLock<MotionPolicy>>,
    reduced_transparency: std::sync::Arc<std::sync::RwLock<bool>>,
}

impl DockPresentationController {
    pub fn new() -> Self {
        Self::default()
    }

    /// Publishes the resolved system entrance and exit motion to both surfaces.
    ///
    /// Invalid easing values are rejected before the render clock can consume them.
    /// Reports whether the shared system motion policy disables transitions.
    /// Both canonical surface transition durations must be zero; a zero value
    /// for only one role does not imply a global reduced-motion preference.
    pub fn reduced_motion(&self) -> bool {
        let motion = *self
            .motion
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        motion.entrance.duration_ms == 0 && motion.exit.duration_ms == 0
    }

    /// Publishes the session-wide reduced-transparency preference to renderers.
    pub fn set_reduced_transparency(&self, reduced: bool) -> bool {
        let mut current = self
            .reduced_transparency
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *current == reduced {
            return false;
        }
        *current = reduced;
        true
    }

    /// Returns whether floating shell surfaces must use opaque materials.
    pub fn reduced_transparency(&self) -> bool {
        *self
            .reduced_transparency
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn set_motion_policy(&self, entrance: MotionStyle, exit: MotionStyle) -> bool {
        if !entrance.is_valid() || !exit.is_valid() {
            return false;
        }
        *self
            .motion
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = MotionPolicy { entrance, exit };

        // Enabling reduced motion takes effect immediately, including for
        // transitions already in flight; no surface is left half-presented.
        if entrance.duration_ms == 0 && exit.duration_ms == 0 {
            let now = std::time::Instant::now();
            let mut dock = self
                .dock
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            dock.from = dock.to;
            dock.started = now;
            dock.duration = std::time::Duration::ZERO;

            let mut launcher = self
                .launcher
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            launcher.from = launcher.to;
            launcher.started = now;
            launcher.duration = std::time::Duration::ZERO;
        }
        true
    }

    pub fn set_style(&self, style: DockPresentationStyle) -> bool {
        if !style.is_valid() {
            return false;
        }
        *self
            .style
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = style;
        true
    }

    pub fn style(&self) -> DockPresentationStyle {
        *self
            .style
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Changes Dock visibility while preserving the sampled position on reversal.
    pub fn set_dock_visible(&self, visible: bool) {
        self.set_dock_visible_at(visible, std::time::Instant::now());
    }

    fn set_dock_visible_at(&self, visible: bool, now: std::time::Instant) {
        let motion = *self
            .motion
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.dock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .set_visible(visible, now, motion.entrance, motion.exit);
    }

    /// Returns the sampled Dock transition for one compositor frame.
    pub fn dock_presentation(&self, now: std::time::Instant) -> DockMotionPresentation {
        self.dock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .sample(now)
    }

    /// Changes Launcher visibility, preserving the sampled position on reversal.
    pub fn set_launcher_open(&self, open: bool) {
        let motion = *self
            .motion
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.launcher
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .set_open(
                open,
                std::time::Instant::now(),
                motion.entrance,
                motion.exit,
            );
    }

    /// Returns a monotonic animation snapshot for the compositor render loop.
    pub fn launcher_presentation(&self, now: std::time::Instant) -> LauncherPresentation {
        self.launcher
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .sample(now)
    }

    /// Returns whether the Launcher is currently visible or transitioning.
    pub fn launcher_open(&self) -> bool {
        self.launcher_presentation(std::time::Instant::now())
            .visible
    }
}

#[cfg(test)]
mod launcher_transition_tests {
    use super::DockPresentationController;
    use std::time::{Duration, Instant};

    #[test]
    fn dock_reveals_and_retracts_with_bounded_motion() {
        let controller = DockPresentationController::new();
        let start = Instant::now();
        controller.set_dock_visible_at(false, start);
        let hidden = controller.dock_presentation(start + Duration::from_millis(200));
        assert!(!hidden.visible);
        assert_eq!(hidden.progress, 0.0);

        let opening_start = start + Duration::from_millis(200);
        controller.set_dock_visible_at(true, opening_start);
        let opening = controller.dock_presentation(opening_start + Duration::from_millis(90));
        assert!(opening.visible);
        assert!(opening.active);
        assert!(opening.progress > 0.0 && opening.progress < 1.0);
        assert!(opening.offset_y > 0.0 && opening.offset_y < 10.0);

        let closing_start = opening_start + Duration::from_millis(90);
        controller.set_dock_visible_at(false, closing_start);
        let closing = controller.dock_presentation(closing_start + Duration::from_millis(200));
        assert!(!closing.active);
        assert_eq!(closing.progress, 0.0);
        assert!(!closing.visible);
    }

    #[test]
    fn launcher_opens_and_closes_with_a_bounded_transition() {
        let controller = DockPresentationController::new();
        let start = Instant::now();
        controller.set_launcher_open(true);
        let opening = controller.launcher_presentation(start + Duration::from_millis(110));
        assert!(opening.visible);
        assert!(opening.active);
        assert!(opening.progress > 0.0 && opening.progress < 1.0);

        controller.set_launcher_open(false);
        let closing = controller.launcher_presentation(Instant::now() + Duration::from_millis(300));
        assert!(!closing.active);
        assert_eq!(closing.progress, 0.0);
        assert!(!closing.visible);
    }

    #[test]
    fn reversing_launcher_transition_preserves_sampled_progress() {
        let controller = DockPresentationController::new();
        controller.set_launcher_open(true);
        std::thread::sleep(Duration::from_millis(35));
        let before = controller.launcher_presentation(Instant::now()).progress;
        controller.set_launcher_open(false);
        let after = controller.launcher_presentation(Instant::now()).progress;
        assert!((after - before).abs() < 0.04);
        assert!(controller.launcher_presentation(Instant::now()).active);
    }

    #[test]
    fn dock_pointer_edge_stress_never_jumps_or_leaves_bounds() {
        let controller = DockPresentationController::new();
        let start = Instant::now();

        for step in 0..25_000_u64 {
            let now = start + Duration::from_micros(step * 500);
            let before = controller.dock_presentation(now);
            controller.set_dock_visible_at(step % 2 == 0, now);
            let after = controller.dock_presentation(now);

            assert!((0.0..=1.0).contains(&after.progress));
            assert!(after.offset_y.is_finite());
            assert!((0.0..=10.0).contains(&after.offset_y));
            assert!((after.progress - before.progress).abs() < 0.0001);
            assert!((after.offset_y - before.offset_y).abs() < 0.0001);
        }
    }

    #[test]
    fn launcher_open_close_stress_keeps_transition_state_valid() {
        let controller = DockPresentationController::new();
        let start = Instant::now();

        for step in 0..25_000_u64 {
            let now = start + Duration::from_micros(step * 500);
            {
                let motion = *controller
                    .motion
                    .read()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                controller
                    .launcher
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .set_open(step % 2 == 0, now, motion.entrance, motion.exit);
            }
            let frame = controller.launcher_presentation(now);
            assert!(frame.progress.is_finite());
            assert!((0.0..=1.0).contains(&frame.progress));
            assert!(frame.visible || frame.progress == 0.0);
        }
    }
}
