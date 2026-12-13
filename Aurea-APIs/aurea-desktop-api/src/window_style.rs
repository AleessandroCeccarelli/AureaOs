// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Canonical window behavior and visual language shared by the compositor,
//! AureaOS shell and appearance-aware applications.
//!
//! Applications consume this contract; the compositor remains authoritative
//! for system decorations, focus, placement, stacking and window lifecycle.

use std::sync::{
    Arc, Mutex,
    mpsc::{self, Receiver, Sender},
};

use crate::appearance::{
    AppearanceSnapshot, FormRole, MotionRole, MotionStyle, SemanticColorRole,
};

/// Canonical logical window geometry.
pub mod metrics {
    /// Standard system caption height.
    pub const CAPTION_HEIGHT: f64 = 36.0;
    /// Radius for ordinary AureaOS top-level windows.
    pub const WINDOW_RADIUS: f64 = 12.0;
    /// Radius for compact system surfaces and window controls.
    pub const CONTROL_RADIUS: f64 = 8.0;
    /// Standard visible border width.
    pub const WINDOW_BORDER_WIDTH: f64 = 1.0;
    /// Focus outline width, independent of display scale.
    pub const FOCUS_BORDER_WIDTH: f64 = 2.0;
    /// Focus outline corner radius.
    pub const FOCUS_CORNER_RADIUS: f64 = 10.0;
    /// Standard resize hit region, including invisible edge affordance.
    pub const RESIZE_HIT_WIDTH: f64 = 6.0;
}

/// Standard interaction rules. These describe behavior, not a requirement
/// that an application implement its own window manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowBehaviorPolicy {
    /// A single click on an unfocused window activates it.
    pub click_activates_window: bool,
    /// Double-clicking the draggable caption toggles maximize/restore.
    pub double_click_caption_toggles_maximize: bool,
    /// Caption dragging moves the window.
    pub caption_drag_moves_window: bool,
    /// Resize handles are owned by the system compositor.
    pub compositor_owns_resize: bool,
    /// The compositor owns close/minimize/maximize controls.
    pub compositor_owns_caption_controls: bool,
    /// Focus follows keyboard ownership, never pointer hover or selection.
    pub focus_follows_keyboard_target: bool,
    /// Focus is unique across the active desktop session.
    pub single_global_keyboard_focus: bool,
}

impl Default for WindowBehaviorPolicy {
    fn default() -> Self {
        Self {
            click_activates_window: true,
            double_click_caption_toggles_maximize: true,
            caption_drag_moves_window: true,
            compositor_owns_resize: true,
            compositor_owns_caption_controls: true,
            focus_follows_keyboard_target: true,
            single_global_keyboard_focus: true,
        }
    }
}

/// Shadow elevation shared by windows, dialogs and transient surfaces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowShadowStyle {
    /// Semantic shadow/elevation level.
    pub elevation: WindowElevation,
    /// Blur radius in logical pixels.
    pub blur_radius: f32,
    /// Vertical offset in logical pixels.
    pub offset_y: f32,
    /// Shadow opacity in the inclusive 0..=1 range.
    pub opacity: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowElevation {
    Flat,
    Window,
    Floating,
    Dialog,
    Menu,
}

impl WindowShadowStyle {
    pub const fn for_elevation(elevation: WindowElevation) -> Self {
        match elevation {
            WindowElevation::Flat => Self { elevation, blur_radius: 0.0, offset_y: 0.0, opacity: 0.0 },
            WindowElevation::Window => Self { elevation, blur_radius: 24.0, offset_y: 8.0, opacity: 0.18 },
            WindowElevation::Floating => Self { elevation, blur_radius: 32.0, offset_y: 12.0, opacity: 0.22 },
            WindowElevation::Dialog => Self { elevation, blur_radius: 36.0, offset_y: 14.0, opacity: 0.26 },
            WindowElevation::Menu => Self { elevation, blur_radius: 20.0, offset_y: 6.0, opacity: 0.20 },
        }
    }

    pub fn is_valid(self) -> bool {
        self.blur_radius.is_finite()
            && self.blur_radius >= 0.0
            && self.offset_y.is_finite()
            && self.opacity.is_finite()
            && (0.0..=1.0).contains(&self.opacity)
    }
}

/// Shared focus treatment. Focus is a state, not a hover decoration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowFocusStyle {
    pub enabled: bool,
    pub color: SemanticColorRole,
    pub border_width: f32,
    pub corner_radius: f32,
    /// Adds a high-contrast outer keyline without changing keyboard focus.
    pub high_contrast_keyline: bool,
}

impl Default for WindowFocusStyle {
    fn default() -> Self {
        Self {
            enabled: true,
            color: SemanticColorRole::Focus,
            border_width: metrics::FOCUS_BORDER_WIDTH as f32,
            corner_radius: metrics::FOCUS_CORNER_RADIUS as f32,
            high_contrast_keyline: true,
        }
    }
}

/// Surface shape and border rules shared by system and application surfaces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowSurfaceStyle {
    pub form_role: FormRole,
    pub corner_radius: f32,
    pub border_width: f32,
    pub border_color: SemanticColorRole,
    pub surface_color: SemanticColorRole,
    /// Requested backdrop blur radius in logical pixels; zero disables sampling.
    pub backdrop_blur_px: f32,
    /// Requested backdrop saturation percentage (100 means unchanged).
    pub saturation_percent: f32,
    pub shadow: WindowShadowStyle,
}

impl Default for WindowSurfaceStyle {
    fn default() -> Self {
        Self {
            form_role: FormRole::Window,
            corner_radius: metrics::WINDOW_RADIUS as f32,
            border_width: metrics::WINDOW_BORDER_WIDTH as f32,
            border_color: SemanticColorRole::SubtleBorder,
            surface_color: SemanticColorRole::WindowSurface,
            backdrop_blur_px: 0.0,
            saturation_percent: 100.0,
            shadow: WindowShadowStyle::for_elevation(WindowElevation::Window),
        }
    }
}

/// Motion defaults for shared window lifecycle and interaction effects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowMotionPolicy {
    pub hover: MotionStyle,
    pub standard: MotionStyle,
    pub entrance: MotionStyle,
    pub exit: MotionStyle,
}

impl Default for WindowMotionPolicy {
    fn default() -> Self {
        Self {
            hover: MotionStyle { duration_ms: 120, easing: [0.2, 0.0, 0.0, 1.0] },
            standard: MotionStyle { duration_ms: 180, easing: [0.2, 0.0, 0.0, 1.0] },
            entrance: MotionStyle { duration_ms: 240, easing: [0.16, 1.0, 0.3, 1.0] },
            exit: MotionStyle { duration_ms: 180, easing: [0.4, 0.0, 1.0, 1.0] },
        }
    }
}

impl WindowMotionPolicy {
    /// Resolves the canonical duration/easing pair for a semantic motion role.
    pub fn style(self, role: MotionRole) -> MotionStyle {
        match role {
            MotionRole::Hover => self.hover,
            MotionRole::Standard => self.standard,
            MotionRole::Entrance => self.entrance,
            MotionRole::Exit => self.exit,
        }
    }

    pub fn is_valid(self) -> bool {
        self.hover.is_valid()
            && self.standard.is_valid()
            && self.entrance.is_valid()
            && self.exit.is_valid()
    }
}

/// Complete visual and interaction contract for top-level windows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowStyleSnapshot {
    /// Canonical system theme, palette and accessibility state.
    pub appearance: AppearanceSnapshot,
    pub behavior: WindowBehaviorPolicy,
    pub surface: WindowSurfaceStyle,
    pub focus: WindowFocusStyle,
    pub motion: WindowMotionPolicy,
    pub floating_shadow: WindowShadowStyle,
    pub dialog_shadow: WindowShadowStyle,
}

impl Default for WindowStyleSnapshot {
    fn default() -> Self {
        Self {
            appearance: AppearanceSnapshot::default(),
            behavior: WindowBehaviorPolicy::default(),
            surface: WindowSurfaceStyle::default(),
            focus: WindowFocusStyle::default(),
            motion: WindowMotionPolicy::default(),
            floating_shadow: WindowShadowStyle::for_elevation(WindowElevation::Floating),
            dialog_shadow: WindowShadowStyle::for_elevation(WindowElevation::Dialog),
        }
    }
}

impl WindowStyleSnapshot {
    /// Applies system accessibility policy without changing window behavior.
    pub fn apply_accessibility(
        mut self,
        accessibility: &crate::accessibility::AccessibilitySnapshot,
    ) -> Self {
        self.appearance = self.appearance.apply_accessibility(accessibility);
        if self.appearance.reduced_motion {
            self.motion = WindowMotionPolicy {
                hover: MotionStyle { duration_ms: 0, easing: [0.0, 0.0, 1.0, 1.0] },
                standard: MotionStyle { duration_ms: 0, easing: [0.0, 0.0, 1.0, 1.0] },
                entrance: MotionStyle { duration_ms: 0, easing: [0.0, 0.0, 1.0, 1.0] },
                exit: MotionStyle { duration_ms: 0, easing: [0.0, 0.0, 1.0, 1.0] },
            };
        }
        self
    }

    pub fn is_valid(self) -> bool {
        self.surface.corner_radius.is_finite()
            && self.surface.corner_radius >= 0.0
            && self.surface.border_width.is_finite()
            && self.surface.border_width >= 0.0
            && self.surface.backdrop_blur_px.is_finite()
            && self.surface.backdrop_blur_px >= 0.0
            && self.surface.saturation_percent.is_finite()
            && (0.0..=300.0).contains(&self.surface.saturation_percent)
            && self.focus.border_width.is_finite()
            && self.focus.border_width >= 0.0
            && self.focus.corner_radius.is_finite()
            && self.focus.corner_radius >= 0.0
            && self.surface.shadow.is_valid()
            && self.floating_shadow.is_valid()
            && self.dialog_shadow.is_valid()
            && self.motion.is_valid()
    }
}

/// Read-only style contract consumed by AureaOS components and compatible apps.
pub trait WindowStyleProvider: Send + Sync {
    fn snapshot(&self) -> WindowStyleSnapshot;
    fn subscribe(&self) -> Receiver<WindowStyleSnapshot>;
}

#[derive(Default)]
struct WindowStyleState {
    snapshot: Option<WindowStyleSnapshot>,
    subscribers: Vec<Sender<WindowStyleSnapshot>>,
}

/// Shared publisher owned by the desktop session/appearance service.
#[derive(Clone)]
pub struct WindowStyleController {
    state: Arc<Mutex<WindowStyleState>>,
}

impl WindowStyleController {
    pub fn new(initial: WindowStyleSnapshot) -> Self {
        Self {
            state: Arc::new(Mutex::new(WindowStyleState {
                snapshot: Some(initial),
                subscribers: Vec::new(),
            })),
        }
    }

    /// Publishes a complete validated style atomically to every subscriber.
    pub fn publish(&self, snapshot: WindowStyleSnapshot) -> Result<bool, WindowStyleError> {
        if !snapshot.is_valid() {
            return Err(WindowStyleError::InvalidStyle);
        }
        let mut state = self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.snapshot == Some(snapshot) {
            return Ok(false);
        }
        state.snapshot = Some(snapshot);
        state.subscribers.retain(|subscriber| subscriber.send(snapshot).is_ok());
        Ok(true)
    }
}

impl Default for WindowStyleController {
    fn default() -> Self {
        Self::new(WindowStyleSnapshot::default())
    }
}

impl WindowStyleProvider for WindowStyleController {
    fn snapshot(&self) -> WindowStyleSnapshot {
        self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
            .snapshot.expect("WindowStyleController is initialized")
    }

    fn subscribe(&self) -> Receiver<WindowStyleSnapshot> {
        let (sender, receiver) = mpsc::channel();
        let mut state = self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(snapshot) = state.snapshot {
            let _ = sender.send(snapshot);
        }
        state.subscribers.push(sender);
        receiver
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowStyleError {
    InvalidStyle,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_window_style_is_valid_and_has_one_keyboard_focus_policy() {
        let style = WindowStyleSnapshot::default();
        assert!(style.is_valid());
        assert!(style.focus.enabled);
        assert!(style.behavior.single_global_keyboard_focus);
        assert!(style.behavior.focus_follows_keyboard_target);
    }

    #[test]
    fn controller_publishes_one_complete_snapshot_to_subscribers() {
        let controller = WindowStyleController::default();
        let receiver = controller.subscribe();
        assert_eq!(receiver.recv().unwrap(), WindowStyleSnapshot::default());

        let mut updated = WindowStyleSnapshot::default();
        updated.focus.border_width = 3.0;
        assert!(controller.publish(updated).unwrap());
        assert_eq!(receiver.recv().unwrap(), updated);
    }

    #[test]
    fn invalid_geometry_is_rejected_before_publication() {
        let controller = WindowStyleController::default();
        let mut invalid = WindowStyleSnapshot::default();
        invalid.focus.corner_radius = f32::NAN;
        assert_eq!(controller.publish(invalid), Err(WindowStyleError::InvalidStyle));
    }

    #[test]
    fn reduced_motion_disables_all_window_transitions() {
        let mut style = WindowStyleSnapshot::default();
        let accessibility = crate::accessibility::AccessibilitySnapshot {
            reduce_motion: true,
            ..crate::accessibility::AccessibilitySnapshot::default()
        };
        style = style.apply_accessibility(&accessibility);
        assert_eq!(style.motion.hover.duration_ms, 0);
        assert_eq!(style.motion.entrance.duration_ms, 0);
    }
}
