// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Technology-independent contracts for the user's desktop space.

mod application_menus;
mod context_menu;
mod dock;
pub mod dock_previews;
mod dock_system_status;
pub mod dock_windows;
mod item;
mod layout;
mod manager;
mod panel_geometry;
mod preferences;
mod stacks;
mod trash_state;
mod wallpaper_preferences;
mod window_preview_layout;

pub use application_menus::{ApplicationMenuBarController, ApplicationMenuBarSnapshot};
pub use context_menu::{
    DesktopContextMenuItem, DesktopContextMenuLayout, DesktopContextMenuRegion,
};
pub use dock::{
    DockMotionPresentation, DockPresentation, DockPresentationController, DockPresentationMode,
    DockPresentationRect, DockPresentationStyle, DockSystemControl, LauncherPresentation,
};
pub use dock_previews::{DockPreviewController, DockPreviewSnapshot, DockPreviewWindow};
pub use dock_system_status::{
    DockAudioSnapshot, DockBluetoothActivity, DockBluetoothSnapshot, DockEthernetSpeed,
    DockNetworkState, DockServiceKind, DockServiceSnapshot, DockSystemStatusController,
    DockSystemStatusSnapshot,
};
pub use dock_windows::{DockWindowId, DockWindowSnapshot, DockWindowsController};
pub use item::{DesktopItem, DesktopItemId, DesktopItemKind, DesktopPosition};
pub use layout::{DesktopHitTest, DesktopPoint, DesktopRect};
pub use manager::{DesktopManager, DesktopManagerError};
pub use panel_geometry::DesktopPanelPlacement;
pub use preferences::{DesktopPreferences, StackGrouping};
pub use stacks::{DesktopStack, DesktopStackCategory, DesktopStackId};
pub use trash_state::DesktopTrashState;
pub use wallpaper_preferences::{WallpaperPreferences, WallpaperScaleMode};
pub use window_preview_layout::{
    DesktopWindowPreview, DesktopWindowPreviewInput, DesktopWindowPreviewLayout,
};
