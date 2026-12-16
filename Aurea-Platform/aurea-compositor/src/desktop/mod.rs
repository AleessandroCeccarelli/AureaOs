// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Compositor-owned desktop surface policy.

mod background;
mod icon_asset_loader;
mod icon_assets;
mod item_geometry;
mod items_snapshot;
mod manager;
mod snapshot;
mod surface;
mod theme;
mod wallpaper;

pub use background::DesktopBackground;
pub(crate) use icon_asset_loader::load_desktop_icon_snapshot;
pub(crate) use icon_assets::aurea_launcher_mark_asset;
pub(crate) use icon_assets::aurea_terminal_application_symbol_asset;
pub(crate) use icon_assets::colosseum_launcher_relief_asset;
pub(crate) use icon_assets::desktop_context_menu_asset;
pub(crate) use icon_assets::desktop_icon_asset;
pub(crate) use icon_assets::launcher_power_action_asset;
pub(crate) use icon_assets::power_confirmation_symbol_asset;
pub(crate) use icon_assets::{DesktopIconAssetDescriptor, DesktopIconTextureKey};
pub(crate) use icon_assets::{
    application_menu_category_symbol_asset, application_menu_row_symbol_asset,
    fluent_settings_symbol_asset, fluent_symbol_asset,
};
pub(crate) use item_geometry::{DESKTOP_ICON_LOGICAL_SIZE, desktop_item_geometries};
pub use items_snapshot::DesktopItemsSnapshot;
pub use manager::DesktopManager;
pub use snapshot::DesktopSnapshot;
pub use surface::DesktopSurface;
pub use theme::DesktopTheme;
pub use wallpaper::{
    DecodedWallpaper, WallpaperAsset, WallpaperAssetError, WallpaperDecodeKey,
    WallpaperDecodeService, WallpaperDecodeServiceError, WallpaperDimensions,
    WallpaperDrawGeometry, WallpaperFitMode, WallpaperFormat, WallpaperLayout, WallpaperManager,
    WallpaperPixelRect, WallpaperPixels, WallpaperPixelsError, WallpaperRuntime, WallpaperSnapshot,
    WallpaperUvRect,
};
