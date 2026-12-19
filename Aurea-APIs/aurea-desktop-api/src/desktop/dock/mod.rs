// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Technology-independent Dock presentation data shared by the shell and compositor.

use crate::appearance::MotionStyle;

mod applications;
mod favorites;
mod previews;
mod quick_settings;
mod system_status;
mod windows;

pub use applications::{
    DesktopApplication, DesktopApplicationsController, DesktopApplicationsSnapshot,
};
pub use favorites::{
    DOCK_FAVORITE_SLOT_COUNT, DockFavoriteDrag, DockFavoritesController, DockFavoritesSnapshot,
};
pub use previews::{
    DockPreviewController, DockPreviewPanelLayout, DockPreviewPresentation, DockPreviewSnapshot,
    DockPreviewWindow,
};
pub use quick_settings::{
    DockQuickSettingsLayout, DockQuickSettingsModule, DockQuickSettingsModuleSpec,
};
pub use system_status::{
    DockAudioSnapshot, DockBluetoothActivity, DockBluetoothSnapshot, DockEthernetSpeed,
    DockNetworkState, DockServiceKind, DockServiceSnapshot, DockSystemStatusController,
    DockSystemStatusSnapshot,
};
pub use windows::{DockWindowId, DockWindowSnapshot, DockWindowsController};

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

/// Shared visual transform for every panel that floats above the Dock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockFloatingPanelTransform {
    /// Uniform scale from 0.96 (entering) to 1.0 (settled).
    pub scale: f32,
    /// Vertical displacement in logical pixels; positive values move down.
    pub offset_y: f32,
    /// Opacity multiplier from 0.0 to 1.0.
    pub opacity: f32,
}

impl DockFloatingPanelTransform {
    /// Shared restrained panel transition sampled from normalized visibility.
    ///
    /// The same transform is used for Launcher, window previews and Quick
    /// Settings. It has no overshoot and preserves the panel's Dock-facing edge.
    pub fn from_progress(progress: f32) -> Option<Self> {
        if !progress.is_finite() {
            return None;
        }
        let progress = progress.clamp(0.0, 1.0);
        Some(Self {
            scale: 0.96 + 0.04 * progress,
            offset_y: (1.0 - progress) * 8.0,
            opacity: progress,
        })
    }

    /// Applies the shared transform while keeping the panel's lower edge anchored.
    pub fn apply_bottom_anchored(
        self,
        rect: DockPresentationRect,
        anchor_x: f32,
    ) -> Option<DockPresentationRect> {
        if !rect.is_valid() || !anchor_x.is_finite() {
            return None;
        }
        let width = rect.width * self.scale;
        let height = rect.height * self.scale;
        let transformed = DockPresentationRect {
            x: anchor_x + (rect.x - anchor_x) * self.scale,
            y: rect.y + rect.height - height + self.offset_y,
            width,
            height,
        };
        transformed.is_valid().then_some(transformed)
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

    fn slot_offset(self, scale: f32) -> f32 {
        match self {
            Self::Volume => 20.0 * scale,
            Self::Network => 66.0 * scale,
            Self::Bluetooth => 112.0 * scale,
            Self::Clock => 166.0 * scale,
        }
    }
}

/// Immutable, renderer-independent description of one Dock frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockPresentation {
    pub visible: bool,
    /// Number of Shell-resolved pinned applications currently displayed.
    pub quick_launch_count: usize,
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
    /// Scales the horizontal Dock layout on compact outputs. The factor is
    /// shared by both fixed zones and the running-app viewport so hit targets
    /// and artwork remain aligned without allowing either side to drift.
    fn horizontal_scale(self) -> f32 {
        (self.surface.width / 1920.0).clamp(0.65, 1.0)
    }

    /// Canonical resting rectangle of the Launcher content panel.
    ///
    /// Renderer and pointer routing must use this geometry rather than
    /// maintaining independent copies of the output-relative placement rules.
    pub fn launcher_panel_rect(self, output_size: (f32, f32)) -> Option<DockPresentationRect> {
        let (logical_width, logical_height) = output_size;
        if !logical_width.is_finite()
            || !logical_height.is_finite()
            || logical_width <= 0.0
            || logical_height <= 0.0
        {
            return None;
        }
        let width = (logical_width * 0.50).min(1280.0);
        let height = (logical_height * 0.65).min(720.0);
        let x = (self.launcher_mark.x + self.launcher_mark.width * 0.68)
            .min((logical_width - 32.0).max(0.0));
        let y = (self.launcher_mark.y + 12.0 - height).max(16.0);
        let width = width.min((logical_width - x - 16.0).max(0.0));
        let height = height.min((self.launcher_mark.y + 12.0 - y).max(0.0));
        let rect = DockPresentationRect {
            x,
            y,
            width,
            height,
        };
        rect.is_valid().then_some(rect)
    }

    /// Animated output-local Launcher panel bounds shared by artwork and input.
    ///
    /// The left edge remains anchored to the Aurea mark while the panel grows
    /// rightward and upward from its Dock-attached lower edge.
    pub fn launcher_panel_rect_at_progress(
        self,
        output_size: (f32, f32),
        progress: f32,
    ) -> Option<DockPresentationRect> {
        let panel = self.launcher_panel_rect(output_size)?;
        if !progress.is_finite() {
            return None;
        }
        DockFloatingPanelTransform::from_progress(progress)?.apply_bottom_anchored(panel, panel.x)
    }

    /// Animated output-local hit geometry for one visible Launcher tile.
    ///
    /// The panel transform matches the artwork animation: its left edge stays
    /// fixed while it grows from the Dock-attached lower edge. This convenience
    /// method keeps callers from accidentally hit-testing resting coordinates
    /// against an animated panel.
    pub fn launcher_application_tile_rect_at_progress(
        self,
        output_size: (f32, f32),
        progress: f32,
        index: usize,
        application_count: usize,
    ) -> Option<DockPresentationRect> {
        let panel = self.launcher_panel_rect_at_progress(output_size, progress)?;
        Self::launcher_application_tile_rect(panel, index, application_count)
    }

    /// Resolves an output-local pointer position to a visible Launcher tile.
    ///
    /// This is deliberately geometry-only: callers provide the same catalog
    /// count captured by the render scene, then resolve the returned index to
    /// that immutable catalog snapshot. Hidden catalog entries are never hit.
    pub fn launcher_application_index_at_progress(
        self,
        output_size: (f32, f32),
        progress: f32,
        point: (f32, f32),
        application_count: usize,
    ) -> Option<usize> {
        if !point.0.is_finite() || !point.1.is_finite() {
            return None;
        }
        (0..application_count.min(6)).find(|index| {
            self.launcher_application_tile_rect_at_progress(
                output_size,
                progress,
                *index,
                application_count,
            )
            .is_some_and(|rect| rect.contains(point))
        })
    }

    /// Output-local hit geometry for one visible Launcher application tile.
    ///
    /// Coordinates share the 256×192 content-snapshot coordinate space used by
    /// the Launcher artwork. Keeping this transform in the presentation API
    /// lets pointer routing use exactly the same tile bounds as rendering.
    pub fn launcher_application_tile_rect(
        panel: DockPresentationRect,
        index: usize,
        application_count: usize,
    ) -> Option<DockPresentationRect> {
        const SNAPSHOT_WIDTH: f32 = 256.0;
        const SNAPSHOT_HEIGHT: f32 = 192.0;
        const TILE_WIDTH: f32 = 106.0;
        const TILE_HEIGHT: f32 = 16.0;
        const TILE_GAP_X: f32 = 10.0;
        const TILE_GAP_Y: f32 = 2.0;
        const FIRST_X: f32 = 20.0;
        const FIRST_Y: f32 = 132.0;
        const VISIBLE_TILES: usize = 6;

        if !panel.is_valid() || index >= application_count.min(VISIBLE_TILES) {
            return None;
        }

        let scale_x = panel.width / SNAPSHOT_WIDTH;
        let scale_y = panel.height / SNAPSHOT_HEIGHT;
        let column = (index % 2) as f32;
        let row = (index / 2) as f32;
        let rect = DockPresentationRect {
            x: panel.x + (FIRST_X + column * (TILE_WIDTH + TILE_GAP_X)) * scale_x,
            y: panel.y + (FIRST_Y + row * (TILE_HEIGHT + TILE_GAP_Y)) * scale_y,
            width: TILE_WIDTH * scale_x,
            height: TILE_HEIGHT * scale_y,
        };
        rect.is_valid().then_some(rect)
    }

    /// Recessed, five-slot favorite well integrated into the Dock surface.
    ///
    /// A compact continuous inset tray sized for five overlaid favorite icons.
    pub fn quick_launch_well_rect(self) -> DockPresentationRect {
        const REFERENCE_LEFT_INSET: f32 = 108.0;
        const REFERENCE_WIDTH: f32 = 178.0;
        const REFERENCE_HEIGHT: f32 = 36.0;
        let scale = self.horizontal_scale();
        let width = (REFERENCE_WIDTH * scale).min((self.surface.width - 24.0).max(0.0));
        let height = (REFERENCE_HEIGHT * scale).min(self.surface.height);
        let x = (REFERENCE_LEFT_INSET * scale).min((self.surface.width - width).max(0.0));
        DockPresentationRect {
            x,
            y: self.surface.y + (self.surface.height - height) / 2.0,
            width,
            height,
        }
    }

    /// Canonical output-local geometry for a pinned Quick Launch application.
    ///
    /// Five icon hit targets are laid out over the continuous favorite tray.
    /// Application identity and launch behavior remain outside this API.
    pub fn quick_launch_icon_rect(
        self,
        index: usize,
        count: usize,
    ) -> Option<DockPresentationRect> {
        const FIRST_INSET: f32 = 10.0;
        const REFERENCE_ICON_SIZE: f32 = 24.0;
        const REFERENCE_ICON_GAP: f32 = 8.0;
        const SLOT_CAPACITY: usize = 5;
        if count == 0 || index >= count || index >= SLOT_CAPACITY {
            return None;
        }
        let scale = self.horizontal_scale();
        let inset = FIRST_INSET * scale;
        let icon_size = REFERENCE_ICON_SIZE * scale;
        let icon_gap = REFERENCE_ICON_GAP * scale;
        let well = self.quick_launch_well_rect();
        let x = well.x + inset + index as f32 * (icon_size + icon_gap);
        (x + icon_size <= well.x + well.width - inset).then_some(DockPresentationRect {
            x,
            y: self.surface.y + (self.surface.height - icon_size) / 2.0,
            width: icon_size,
            height: icon_size,
        })
    }

    /// Pointer target for a favorite icon, larger than its visible artwork.
    ///
    /// The enlarged target makes drag-and-drop replacement forgiving without
    /// changing the visual spacing or the normal single-click launch geometry.
    /// Its center follows the animated icon rectangle so hit testing remains
    /// aligned while neighboring favorites make room for a drop.
    pub fn quick_launch_icon_hit_rect_for_drop(
        self,
        index: usize,
        count: usize,
        target_slot: Option<usize>,
        progress: f32,
    ) -> Option<DockPresentationRect> {
        let hit_size = 40.0 * self.horizontal_scale();
        let icon = self.quick_launch_icon_rect_for_drop(index, count, target_slot, progress)?;
        let well = self.quick_launch_well_rect();
        let hit = DockPresentationRect {
            x: icon.x + (icon.width - hit_size) / 2.0,
            y: icon.y + (icon.height - hit_size) / 2.0,
            width: hit_size,
            height: hit_size,
        };

        // Keep the enlarged target inside the favorite well. This prevents a
        // drag near the Launcher mark or the Dock's running-app zone from
        // replacing a favorite unintentionally.
        let left = well.x;
        let right = well.x + well.width;
        let top = self.surface.y;
        let bottom = self.surface.y + self.surface.height;
        let x = hit.x.max(left);
        let y = hit.y.max(top);
        let clipped = DockPresentationRect {
            x,
            y,
            width: (hit.x + hit.width).min(right) - x,
            height: (hit.y + hit.height).min(bottom) - y,
        };
        clipped.is_valid().then_some(clipped)
    }

    /// Favorite icon geometry sampled during a drop-over replacement animation.
    ///
    /// The target slot gently widens while neighboring icons spread apart to
    /// make room. Progress is clamped so interrupted pointer motion is stable.
    pub fn quick_launch_icon_rect_for_drop(
        self,
        index: usize,
        count: usize,
        target_slot: Option<usize>,
        progress: f32,
    ) -> Option<DockPresentationRect> {
        let mut rect = self.quick_launch_icon_rect(index, count)?;
        let Some(target) = target_slot.filter(|slot| *slot < count && *slot < 5) else {
            return Some(rect);
        };
        let progress = if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if progress <= 0.0 {
            return Some(rect);
        }

        let expansion = 8.0 * progress;
        let spread = 2.5 * progress;
        if index == target {
            rect.x -= expansion * 0.5;
            rect.width += expansion;
        } else if index < target {
            rect.x -= spread * (target - index) as f32;
        } else {
            rect.x += spread * (index - target) as f32;
        }
        Some(rect)
    }

    /// Returns the favorite slot currently under an output-local pointer.
    ///
    /// Hit testing uses the same interpolated rectangles as the drop animation,
    /// so the visual expansion and the actual replacement target cannot diverge.
    /// The caller supplies pointer coordinates with the Dock's vertical motion
    /// already compensated.
    pub fn quick_launch_drop_target(
        self,
        point: (f32, f32),
        count: usize,
        target_slot: Option<usize>,
        progress: f32,
    ) -> Option<usize> {
        if !point.0.is_finite() || !point.1.is_finite() {
            return None;
        }

        (0..count.min(5)).find(|index| {
            self.quick_launch_icon_hit_rect_for_drop(*index, count, target_slot, progress)
                .is_some_and(|rect| rect.contains(point))
        })
    }

    /// Canonical glyph geometry for the Dock's Quaero entry point.
    ///
    /// Quaero remains in the fixed right zone before the System Area controls.
    pub fn quaero_icon_rect(self) -> DockPresentationRect {
        const ICON_SIZE: f32 = 26.0;
        let scale = self.horizontal_scale();
        DockPresentationRect {
            x: self.surface.x + self.surface.width - 336.0 * scale,
            y: self.surface.y + (self.surface.height - ICON_SIZE * scale) / 2.0,
            width: ICON_SIZE * scale,
            height: ICON_SIZE * scale,
        }
    }

    /// Accessible pointer target surrounding the Quaero glyph.
    pub fn quaero_hit_rect(self) -> DockPresentationRect {
        let hit_size = 40.0 * self.horizontal_scale();
        let icon = self.quaero_icon_rect();
        DockPresentationRect {
            x: icon.x + (icon.width - hit_size) / 2.0,
            y: self.surface.y + (self.surface.height - hit_size) / 2.0,
            width: hit_size,
            height: hit_size,
        }
    }

    /// Canonical glyph geometry for a fixed System Area control.
    pub fn system_control_icon_rect(self, control: DockSystemControl) -> DockPresentationRect {
        const ICON_SIZE: f32 = 20.0;
        let scale = self.horizontal_scale();
        DockPresentationRect {
            x: self.surface.x + self.surface.width - 282.0 * scale + control.slot_offset(scale),
            y: self.surface.y + (self.surface.height - ICON_SIZE * scale) / 2.0,
            width: ICON_SIZE * scale,
            height: ICON_SIZE * scale,
        }
    }

    /// One shared clickable target enclosing Volume, Network and Bluetooth.
    ///
    /// The clock remains a separate target. This lets the three status glyphs
    /// behave as one coherent System Controls container.
    pub fn system_controls_container_rect(self) -> DockPresentationRect {
        let volume = self.system_control_hit_rect(DockSystemControl::Volume);
        let bluetooth = self.system_control_hit_rect(DockSystemControl::Bluetooth);
        let left = volume.x.min(bluetooth.x);
        let right = (volume.x + volume.width).max(bluetooth.x + bluetooth.width);
        DockPresentationRect {
            x: left,
            y: volume.y,
            width: right - left,
            height: volume.height,
        }
    }

    /// Accessible pointer target surrounding a System Area glyph.
    ///
    /// The hit target is deliberately larger than the artwork and remains
    /// anchored to the same fixed right-side reservation.
    pub fn system_control_hit_rect(self, control: DockSystemControl) -> DockPresentationRect {
        let hit_size = 40.0 * self.horizontal_scale();
        let icon = self.system_control_icon_rect(control);
        DockPresentationRect {
            x: icon.x + (icon.width - hit_size) / 2.0,
            y: self.surface.y + (self.surface.height - hit_size) / 2.0,
            width: hit_size,
            height: hit_size,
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
        // Reserve the complete five-slot favorite well plus its optical gap.
        const LEFT_RESERVED: f32 = 292.0;
        const RIGHT_RESERVED: f32 = 336.0;
        const ICON_SIZE: f32 = 40.0;
        const ICON_GAP: f32 = 16.0;
        let scale = self.horizontal_scale();
        let left_reserved = LEFT_RESERVED * scale;
        let right_reserved = RIGHT_RESERVED * scale;
        let icon_size = ICON_SIZE * scale;
        let icon_gap = ICON_GAP * scale;

        if count == 0 || !scroll_offset.is_finite() || scroll_offset < 0.0 || index >= count {
            return None;
        }
        let center_left = self.surface.x + left_reserved;
        let center_right = self.surface.x + self.surface.width - right_reserved;
        let center_width = center_right - center_left;
        if !center_width.is_finite() || center_width <= 0.0 {
            return None;
        }
        let content_width = count as f32 * icon_size + count.saturating_sub(1) as f32 * icon_gap;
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
        let x = origin + index as f32 * (icon_size + icon_gap);
        let rect = DockPresentationRect {
            x,
            y: self.surface.y + (self.surface.height - icon_size) / 2.0,
            width: icon_size,
            height: icon_size,
        };
        let viewport = DockPresentationRect {
            x: center_left,
            y: self.surface.y,
            width: center_width,
            height: self.surface.height,
        };
        (rect.x >= viewport.x && rect.x + rect.width <= viewport.x + viewport.width).then_some(rect)
    }

    /// Maximum horizontal offset for the running-app center viewport.
    pub fn running_application_max_scroll(self, count: usize) -> Option<f32> {
        const LEFT_RESERVED: f32 = 292.0;
        const RIGHT_RESERVED: f32 = 336.0;
        const ICON_SIZE: f32 = 40.0;
        const ICON_GAP: f32 = 16.0;
        if count == 0 || !self.surface.is_valid() {
            return Some(0.0);
        }
        let scale = self.horizontal_scale();
        let icon_size = ICON_SIZE * scale;
        let icon_gap = ICON_GAP * scale;
        let center_width = self.surface.width - (LEFT_RESERVED + RIGHT_RESERVED) * scale;
        if !center_width.is_finite() || center_width <= 0.0 {
            return None;
        }
        let content_width = count as f32 * icon_size + count.saturating_sub(1) as f32 * icon_gap;
        content_width
            .is_finite()
            .then_some((content_width - center_width).max(0.0))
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
#[path = "../../../tests/unit/desktop/dock_tests.rs"]
mod tests;

/// Theme-aware Dock material and sizing preferences published by the shell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockPresentationStyle {
    /// Number of installed, user-pinned applications in the favorite tray.
    pub quick_launch_count: usize,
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
            quick_launch_count: 0,
            mode: DockPresentationMode::Intelligent,
            surface_rgb: [243, 243, 243],
            surface_opacity: 0.78,
            border_rgb: [255, 255, 255],
            text_rgb: [26, 26, 26],
            corner_radius: 22.0,
            surface_height: 52.0,
            launcher_mark_size: 64.0,
            launcher_mark_overhang: 6.0,
            bottom_inset: 8.0,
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
        // The fixed favorite and System Area zones need a meaningful center
        // viewport. Below this width the Dock would render overlapping controls
        // and leave no usable space for running applications.
        const MIN_OUTPUT_WIDTH: f32 = 640.0;
        if !width.is_finite()
            || !height.is_finite()
            || width < MIN_OUTPUT_WIDTH
            || height <= 0.0
        {
            return None;
        }

        // Keep the Dock visually balanced on compact laptop panels and
        // small displays without enlarging it beyond the approved 900 px
        // reference height. The scale is shared by the surface, launcher mark,
        // overhang, inset and corner radius so their proportions stay coherent.
        let vertical_scale = (height / 900.0).clamp(0.78, 1.0);
        let surface_height = self.surface_height * vertical_scale;
        let bottom_inset = self.bottom_inset * vertical_scale;
        let launcher_mark_size = self.launcher_mark_size * vertical_scale;
        let launcher_mark_overhang = self.launcher_mark_overhang * vertical_scale;
        let corner_radius = self.corner_radius * vertical_scale;
        if surface_height + bottom_inset > height
            || launcher_mark_size + launcher_mark_overhang > height
        {
            return None;
        }
        let surface_y = height - bottom_inset - surface_height;
        let mark_y = surface_y - launcher_mark_overhang;
        // The launcher mark is a fixed left anchor. Quick Launch begins at
        // x=112 logical px, leaving a small optical gap after the mark.
        const LAUNCHER_LEFT_INSET: f32 = 18.0;
        let mark_x = LAUNCHER_LEFT_INSET;
        if mark_x < 0.0 {
            return None;
        }
        let surface = DockPresentation {
            visible,
            quick_launch_count: self.quick_launch_count.min(5),
            mode: self.mode,
            surface: DockPresentationRect {
                x: 0.0,
                y: surface_y,
                width,
                height: surface_height,
            },
            launcher_mark: DockPresentationRect {
                x: mark_x,
                y: mark_y,
                width: launcher_mark_size,
                height: launcher_mark_size,
            },
            surface_rgb: self.surface_rgb,
            surface_opacity: self.surface_opacity,
            border_rgb: self.border_rgb,
            text_rgb: self.text_rgb,
            corner_radius: corner_radius.min(surface_height.min(width) / 2.0),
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
    quick_settings: std::sync::Arc<std::sync::Mutex<LauncherTransition>>,
    dock: std::sync::Arc<std::sync::Mutex<DockTransition>>,
    motion: std::sync::Arc<std::sync::RwLock<MotionPolicy>>,
    reduced_transparency: std::sync::Arc<std::sync::RwLock<bool>>,
    running_apps_scroll_offset: std::sync::Arc<std::sync::Mutex<f32>>,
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

            let mut quick_settings = self
                .quick_settings
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            quick_settings.from = quick_settings.to;
            quick_settings.started = now;
            quick_settings.duration = std::time::Duration::ZERO;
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

    /// Changes Quick Settings visibility using the same resolved motion policy as the Dock and Launcher.
    /// Reversals begin at the currently sampled progress, so a rapid second click never jumps.
    pub fn set_quick_settings_open(&self, open: bool) {
        self.set_quick_settings_open_at(open, std::time::Instant::now());
    }

    fn set_quick_settings_open_at(&self, open: bool, now: std::time::Instant) {
        let motion = *self
            .motion
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.quick_settings
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .set_open(open, now, motion.entrance, motion.exit);
    }

    /// Returns the sampled Quick Settings transition for one compositor frame.
    pub fn quick_settings_presentation(&self, now: std::time::Instant) -> LauncherPresentation {
        self.quick_settings
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .sample(now)
    }

    /// Advances the running-application viewport without moving either fixed Dock zone.
    /// The geometry layer clamps this value against the current content extent.
    pub fn scroll_running_apps_by(&self, delta: f32, maximum: f32) -> Option<f32> {
        if !delta.is_finite() || !maximum.is_finite() || maximum < 0.0 {
            return None;
        }
        let mut offset = self
            .running_apps_scroll_offset
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *offset = (*offset + delta).clamp(0.0, maximum);
        Some(*offset)
    }

    /// Returns the shared center-zone offset used by artwork, hit testing and previews.
    pub fn running_apps_scroll_offset(&self) -> f32 {
        *self
            .running_apps_scroll_offset
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Resets the center viewport when the running-app content changes or the session ends.
    pub fn reset_running_apps_scroll(&self) {
        *self
            .running_apps_scroll_offset
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = 0.0;
    }

    /// Returns whether the Launcher is currently visible or transitioning.
    pub fn launcher_open(&self) -> bool {
        self.launcher_presentation(std::time::Instant::now())
            .visible
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/desktop/dock_launcher_transition_tests.rs"]
mod launcher_transition_tests;
