// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Desktop artwork snapshots and GLES render elements for Smithay outputs.

use super::*;

use std::path::PathBuf;

use crate::desktop::{
    DesktopTheme, application_icon_asset, aurea_launcher_mark_asset,
    colosseum_launcher_relief_asset, desktop_context_menu_asset, desktop_icon_asset,
    desktop_item_geometries, fluent_settings_symbol_asset, fluent_symbol_asset,
    launcher_power_action_asset, load_desktop_icon_snapshot, power_confirmation_symbol_asset,
};

use crate::render::text::draw_ui_text;
use aurea_desktop_api::{
    desktop::{
        DesktopPoint, DesktopRect, DesktopTrashState, DesktopWindowPreviewInput,
        DesktopWindowPreviewLayout,
    },
    desktop_interaction::{DesktopPanelKind, PowerAction},
};
use aurea_human_interfaces::localization::{Locale, SettingsText};

mod desktop_items;
mod desktop_overlays;
mod dock;
mod launcher;
mod launcher_clipboard;
mod notification_center;
mod notifications;
mod panel_density;
mod panels;
mod preload;
mod quick_sliders;
mod quick_tiles;
mod touchscreen_calibration;

mod snapshots;
pub(crate) use snapshots::*;

#[cfg(test)]
#[path = "../../../tests/unit/drm/smithay_output/artwork_context_menu_geometry_tests.rs"]
mod context_menu_geometry_tests;

#[cfg(test)]
#[path = "../../../tests/unit/drm/smithay_output/artwork_panel_raster_tests.rs"]
mod panel_raster_tests;

#[cfg(test)]
#[path = "../../../tests/unit/drm/smithay_output/artwork_selection_outline_tests.rs"]
mod selection_outline_tests;

#[cfg(test)]
#[path = "../../../tests/unit/drm/smithay_output/artwork_dock_launcher_material_tests.rs"]
mod dock_launcher_material_tests;
