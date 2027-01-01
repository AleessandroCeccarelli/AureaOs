// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2027 Alessandro Ceccarelli

//! Stable semantic appearance identities and renderer-independent motion contracts.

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
