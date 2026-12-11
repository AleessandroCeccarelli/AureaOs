// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared appearance and accessibility preferences for AureaOS applications.
//!
//! Actual color values remain owned by AureaOS Human Interfaces tokens. This
//! contract exposes stable semantic roles, not duplicated palette literals.

use std::sync::{
    Arc, Mutex,
    mpsc::{self, Receiver, Sender},
};

/// System-managed environmental adaptation, separate from the Light/Dark theme.
pub mod lumen;

/// User's requested appearance policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemePreference {
    /// Follow the system's resolved appearance policy.
    #[default]
    System,
    Light,
    Dark,
}

/// Resolved color scheme currently active for applications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorScheme {
    #[default]
    Light,
    Dark,
}

/// Stable semantic color roles mapped to the canonical Human Interfaces tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SemanticColorRole {
    DesktopSurface,
    WindowSurface,
    PanelSurface,
    ElevatedSurface,
    StrongSurface,
    PrimaryText,
    SecondaryText,
    MutedText,
    /// Hyperlinks and other text actions; use sparingly, not for ordinary body copy.
    LinkText,
    /// Foreground content placed on the primary action surface.
    TextOnAccent,
    PrimaryAccent,
    StrongAccent,
    SoftAccent,
    SubtleBorder,
    StrongBorder,
    Focus,
    Success,
    Warning,
    Critical,
    ControlFill,
    ControlFillHover,
    ControlFillPressed,
    ControlHoverOverlay,
    ControlPressedOverlay,
    ControlBorder,
    ControlBorderHover,
    PrimaryButtonFill,
    PrimaryButtonHover,
    PrimaryButtonPressed,
    PrimaryButtonText,
    DockSurface,
    DockSurfaceStrong,
    PanelSurfaceStrong,
    NotificationSurface,
    GlassSurface,
}

/// Semantic motion intents shared by system surfaces and applications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MotionRole {
    /// Short feedback for pointer and keyboard hover states.
    Hover,
    /// Ordinary transitions such as tab and selection changes.
    Standard,
    /// Window and panel entrance transitions.
    Entrance,
    /// Window and panel dismissal transitions.
    Exit,
}

/// Renderer-independent transition duration and easing contract.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotionStyle {
    /// Transition duration in milliseconds. Zero means apply immediately.
    pub duration_ms: u16,
    /// CSS cubic-bezier control points [x1, y1, x2, y2].
    pub easing: [f32; 4],
}

impl MotionStyle {
    /// Rejects invalid easing coordinates before they enter a frame clock.
    pub fn is_valid(self) -> bool {
        self.easing.iter().all(|value| value.is_finite())
            && (0.0..=1.0).contains(&self.easing[0])
            && (0.0..=1.0).contains(&self.easing[2])
    }
}

impl MotionRole {
    /// Returns the canonical duration and easing token names.
    pub const fn token_names(self) -> (&'static str, &'static str) {
        match self {
            Self::Hover => ("--aurea-motion-hover", "--aurea-motion-easing-standard"),
            Self::Standard => ("--aurea-motion-standard", "--aurea-motion-easing-standard"),
            Self::Entrance => ("--aurea-motion-entrance", "--aurea-motion-easing-entrance"),
            Self::Exit => ("--aurea-motion-exit", "--aurea-motion-easing-exit"),
        }
    }
}

impl SemanticColorRole {
    /// Returns the canonical token name from the AureaOS Human Interfaces token file.
    pub const fn token_name(self) -> &'static str {
        match self {
            Self::DesktopSurface => "--aurea-surface-desktop",
            Self::WindowSurface => "--aurea-surface-window",
            Self::PanelSurface => "--aurea-surface-panel",
            Self::ElevatedSurface => "--aurea-surface-elevated",
            Self::StrongSurface => "--aurea-surface-strong",
            Self::PrimaryText => "--aurea-text-primary",
            Self::SecondaryText => "--aurea-text-secondary",
            Self::MutedText => "--aurea-text-muted",
            Self::LinkText => "--aurea-accent-primary",
            Self::TextOnAccent => "--aurea-button-primary-text",
            Self::PrimaryAccent => "--aurea-accent-primary",
            Self::StrongAccent => "--aurea-accent-strong",
            Self::SoftAccent => "--aurea-accent-soft",
            Self::SubtleBorder => "--aurea-border-subtle",
            Self::StrongBorder => "--aurea-border-strong",
            Self::Focus => "--aurea-focus",
            Self::Success => "--aurea-success",
            Self::Warning => "--aurea-warning",
            Self::Critical => "--aurea-critical",
            Self::ControlFill => "--aurea-control-fill",
            Self::ControlFillHover => "--aurea-control-fill-hover",
            Self::ControlFillPressed => "--aurea-control-fill-pressed",
            Self::ControlHoverOverlay => "--aurea-control-hover-overlay",
            Self::ControlPressedOverlay => "--aurea-control-pressed-overlay",
            Self::ControlBorder => "--aurea-control-border",
            Self::ControlBorderHover => "--aurea-control-border-hover",
            Self::PrimaryButtonFill => "--aurea-button-primary-fill",
            Self::PrimaryButtonHover => "--aurea-button-primary-hover",
            Self::PrimaryButtonPressed => "--aurea-button-primary-pressed",
            Self::PrimaryButtonText => "--aurea-button-primary-text",
            Self::DockSurface => "--aurea-dock-bg",
            Self::DockSurfaceStrong => "--aurea-dock-bg-strong",
            Self::PanelSurfaceStrong => "--aurea-panel-bg",
            Self::NotificationSurface => "--aurea-notification-bg",
            Self::GlassSurface => "--aurea-glass-fill",
        }
    }
}

/// Identifier of a centrally managed AureaOS semantic palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PaletteId {
    /// Windows 11-inspired neutral surfaces with a blue interactive accent.
    #[default]
    Aurea,
}

/// Semantic geometry roles mapped to the canonical Human Interfaces form tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FormRole {
    Window,
    Panel,
    Dock,
    Control,
    Notification,
}

impl FormRole {
    pub const fn token_name(self) -> &'static str {
        match self {
            Self::Window => "--aurea-window-radius",
            Self::Panel => "--aurea-panel-radius",
            Self::Dock => "--aurea-dock-radius",
            Self::Control => "--aurea-control-radius",
            Self::Notification => "--aurea-notification-radius",
        }
    }
}

/// System-wide visual identity profile shared by compatible applications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FormProfile {
    /// Approved AureaOS geometry, radii and surface proportions.
    #[default]
    Aurea,
}

/// Appearance state delivered consistently to compatible applications.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppearanceSnapshot {
    pub preference: ThemePreference,
    pub color_scheme: ColorScheme,
    pub palette: PaletteId,
    pub form: FormProfile,
    pub reduced_motion: bool,
    pub reduced_transparency: bool,
    pub high_contrast: bool,
}

impl AppearanceSnapshot {
    /// Projects the canonical session accessibility preferences onto the
    /// visual accessibility fields consumed by appearance-aware clients.
    ///
    /// Accessibility remains the source of truth for these overlapping
    /// preferences. Theme, palette and form identity are left unchanged.
    pub fn apply_accessibility(
        mut self,
        accessibility: &crate::accessibility::AccessibilitySnapshot,
    ) -> Self {
        self.reduced_motion = accessibility.reduce_motion;
        self.reduced_transparency = accessibility.reduce_transparency;
        self.high_contrast = accessibility.high_contrast;
        self
    }
}

/// Read-only application contract for system appearance changes.
///
/// Implementations must provide an initial snapshot and notify subscribers
/// whenever the resolved appearance or an accessibility preference changes.
pub trait AppearanceProvider: Send + Sync {
    /// Returns the most recently published system appearance.
    fn snapshot(&self) -> AppearanceSnapshot;

    /// Subscribes to appearance changes and immediately receives the current snapshot.
    ///
    /// The initial value closes the race between reading `snapshot()` and
    /// registering for updates. Consumers may therefore subscribe first and
    /// use the first received value as their initial state.
    fn subscribe(&self) -> Receiver<AppearanceSnapshot>;
}

#[derive(Default)]
struct AppearanceState {
    snapshot: Option<AppearanceSnapshot>,
    subscribers: Vec<Sender<AppearanceSnapshot>>,
}

/// In-process publisher for the system appearance contract.
///
/// The shell or appearance service owns this controller and publishes resolved
/// snapshots. Applications receive read-only subscriptions through
/// `AppearanceProvider`; they cannot mutate system appearance themselves.
///
/// This is an in-process contract. Cross-process delivery remains the
/// responsibility of the desktop service transport.
#[derive(Clone)]
pub struct AppearanceController {
    state: Arc<Mutex<AppearanceState>>,
}

impl AppearanceController {
    /// Creates a controller with the supplied initial system snapshot.
    pub fn new(initial: AppearanceSnapshot) -> Self {
        Self {
            state: Arc::new(Mutex::new(AppearanceState {
                snapshot: Some(initial),
                subscribers: Vec::new(),
            })),
        }
    }

    /// Publishes a fully resolved system snapshot to every active subscriber.
    ///
    /// Returns `true` only when the effective state changed. Disconnected
    /// subscribers are pruned during publication.
    pub fn publish(&self, snapshot: AppearanceSnapshot) -> bool {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        if state.snapshot == Some(snapshot) {
            return false;
        }

        state.snapshot = Some(snapshot);
        state
            .subscribers
            .retain(|subscriber| subscriber.send(snapshot).is_ok());
        true
    }
}

impl AppearanceProvider for AppearanceController {
    fn snapshot(&self) -> AppearanceSnapshot {
        let state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        state
            .snapshot
            .expect("AppearanceController must be initialized with a snapshot")
    }

    fn subscribe(&self) -> Receiver<AppearanceSnapshot> {
        let (sender, receiver) = mpsc::channel();
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        // A subscriber always receives the current value before later updates.
        if let Some(snapshot) = state.snapshot {
            let _ = sender.send(snapshot);
        }
        state.subscribers.push(sender);
        receiver
    }
}

impl Default for AppearanceSnapshot {
    fn default() -> Self {
        Self {
            preference: ThemePreference::System,
            color_scheme: ColorScheme::Light,
            palette: PaletteId::Aurea,
            form: FormProfile::Aurea,
            reduced_motion: false,
            reduced_transparency: false,
            high_contrast: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AppearanceController, AppearanceProvider, AppearanceSnapshot, ColorScheme, ThemePreference,
    };

    #[test]
    fn accessibility_projection_updates_only_visual_accessibility_fields() {
        let appearance = AppearanceSnapshot {
            preference: ThemePreference::Dark,
            color_scheme: ColorScheme::Dark,
            ..AppearanceSnapshot::default()
        };
        let accessibility = crate::accessibility::AccessibilitySnapshot {
            reduce_motion: true,
            reduce_transparency: true,
            high_contrast: true,
            text_scale_percent: 125,
            ..crate::accessibility::AccessibilitySnapshot::default()
        };

        let resolved = appearance.apply_accessibility(&accessibility);
        assert!(resolved.reduced_motion);
        assert!(resolved.reduced_transparency);
        assert!(resolved.high_contrast);
        assert_eq!(resolved.preference, ThemePreference::Dark);
        assert_eq!(resolved.color_scheme, ColorScheme::Dark);
    }

    #[test]
    fn accessibility_projection_clears_visual_preferences_when_disabled() {
        let appearance = AppearanceSnapshot {
            reduced_motion: true,
            reduced_transparency: true,
            high_contrast: true,
            ..AppearanceSnapshot::default()
        };
        let resolved =
            appearance.apply_accessibility(&crate::accessibility::AccessibilitySnapshot::default());

        assert!(!resolved.reduced_motion);
        assert!(!resolved.reduced_transparency);
        assert!(!resolved.high_contrast);
    }

    #[test]
    fn subscribers_receive_initial_snapshot_and_subsequent_changes() {
        let controller = AppearanceController::new(AppearanceSnapshot::default());
        let receiver = controller.subscribe();

        assert_eq!(receiver.recv().unwrap(), AppearanceSnapshot::default());

        let updated = AppearanceSnapshot {
            preference: ThemePreference::Dark,
            color_scheme: ColorScheme::Dark,
            ..AppearanceSnapshot::default()
        };
        assert!(controller.publish(updated));
        assert_eq!(receiver.recv().unwrap(), updated);
        assert_eq!(controller.snapshot(), updated);
    }

    #[test]
    fn publishing_an_unchanged_snapshot_does_not_emit_redundant_updates() {
        let initial = AppearanceSnapshot::default();
        let controller = AppearanceController::new(initial);
        let receiver = controller.subscribe();

        assert!(!controller.publish(initial));
        assert_eq!(receiver.try_iter().count(), 1);
    }

    #[test]
    fn disconnected_subscribers_are_pruned_on_publication() {
        let controller = AppearanceController::new(AppearanceSnapshot::default());
        let receiver = controller.subscribe();
        drop(receiver);

        let updated = AppearanceSnapshot {
            high_contrast: true,
            ..AppearanceSnapshot::default()
        };
        assert!(controller.publish(updated));
        assert_eq!(controller.state.lock().unwrap().subscribers.len(), 0);
    }
}
