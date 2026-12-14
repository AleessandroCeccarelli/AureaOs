// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Aurea Dock: the native floating desktop bar and its presentation policy.
//!
//! The manager owns user-facing state. Small focused modules define visibility,
//! geometry and semantic sections; rendering and window previews are provided
//! by compositor-side services.

mod appearance;
mod clipboard_history;
mod launcher_mark;
mod layout;
mod manager;
mod motion;
mod preview_manager;
mod quick_launch;
mod quick_settings;
mod running_apps;
mod sections;
mod service_overflow;
mod system_status;
mod visibility;
mod window_previews;
mod zones;

pub use appearance::DockAppearance;
pub use clipboard_history::ClipboardHistoryDockState;
pub use launcher_mark::LauncherMark;
pub use layout::{DockLayout, DockRect};
pub use manager::{DockManager, DockMode};
pub use motion::{DockMotion, DockMotionFrame};
pub use preview_manager::DockPreviewManager;
pub use quick_launch::QuickLaunch;
pub use quick_settings::{QuickSetting, QuickSettings};
pub use running_apps::{DockWindowId, RunningApp, RunningAppGroup, RunningApps};
pub use sections::{DockSection, QuickLaunchApp};
pub use service_overflow::ServiceOverflow;
pub use system_status::{
    AudioStatus, BluetoothActivity, BluetoothStatus, ConnectedDevice, EthernetLinkSpeed,
    NetworkStatus, SystemService, SystemServiceGroups, SystemServiceKind, SystemStatus,
    WirelessSignalLevel,
};
pub use zones::{DockZoneGeometry, DockZoneRect};
pub use window_previews::{
    WindowPreviewGroupRequest, WindowPreviewItem, WindowPreviewMode, WindowPreviewPanelLayout,
    WindowPreviewRect, WindowPreviewRequest, WindowPreviews,
};

/// Compatibility name retained for the desktop state API.
pub type DockState = DockManager;
