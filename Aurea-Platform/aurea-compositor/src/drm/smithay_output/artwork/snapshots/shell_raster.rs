// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Transitional adapter between the compositor presenter and the shell raster
//! crate. Drawing lives in `aurea-panel-raster`; this file only supplies the
//! text painter, the appearance, and converts the result to an upload buffer.

use aurea_desktop_api::desktop::DockPresentationRect;
use aurea_desktop_api::desktop_interaction::notification_toast_layout::CardLayout;
use aurea_desktop_api::desktop_interaction::{
    CenterSnapshot, OsdSnapshot, QuickSlidersSnapshot, QuickTilesSnapshot, ToastEntry, ToastHover,
};
use aurea_panel_raster::{PanelStyle, RasterSurface};

use super::*;
use crate::render::text_painter::shared_text_painter;

pub(crate) fn panel_style(theme: DesktopTheme, locale: Locale, raster_scale: usize) -> PanelStyle {
    PanelStyle {
        painter: shared_text_painter(),
        raster_scale,
        scheme: color_scheme(theme),
        locale,
    }
}

pub(crate) fn upload(surface: RasterSurface) -> Result<ShmBufferSnapshot, String> {
    let (width, height) = (surface.width(), surface.height());
    ShmBufferSnapshot::from_rgba8(width, height, surface.into_pixels())
        .map_err(|error| format!("AureaOS panel raster is invalid: {error}"))
}

pub(crate) fn toast_card_content_snapshot(
    theme: DesktopTheme,
    locale: Locale,
    raster_scale: usize,
    card: &CardLayout,
    entry: &ToastEntry,
    index: usize,
    hover: Option<ToastHover>,
) -> Result<ShmBufferSnapshot, String> {
    let style = panel_style(theme, locale, raster_scale);
    upload(aurea_panel_raster::toast_card_content(
        &style, card, entry, index, hover,
    )?)
}

pub(crate) fn toast_clear_all_snapshot(
    theme: DesktopTheme,
    locale: Locale,
    raster_scale: usize,
    hovered: bool,
) -> Result<ShmBufferSnapshot, String> {
    let style = panel_style(theme, locale, raster_scale);
    upload(aurea_panel_raster::toast_clear_all(&style, hovered)?)
}

pub(crate) fn osd_plate_snapshot(
    theme: DesktopTheme,
    raster_scale: usize,
    osd: &OsdSnapshot,
) -> Result<ShmBufferSnapshot, String> {
    let style = panel_style(theme, Locale::default(), raster_scale);
    upload(aurea_panel_raster::osd_plate(&style, osd)?)
}

pub(crate) fn notification_center_content_snapshot(
    theme: DesktopTheme,
    locale: Locale,
    raster_scale: usize,
    panel: DockPresentationRect,
    center: &CenterSnapshot,
) -> Result<ShmBufferSnapshot, String> {
    let style = panel_style(theme, locale, raster_scale);
    upload(aurea_panel_raster::notification_center_content(
        &style, panel, center,
    )?)
}

pub(crate) fn quick_settings_snapshot(
    theme: DesktopTheme,
    locale: Locale,
    raster_scale: usize,
    tiles: QuickTilesSnapshot,
    sliders: QuickSlidersSnapshot,
) -> Result<ShmBufferSnapshot, String> {
    let style = panel_style(theme, locale, raster_scale);
    upload(aurea_panel_raster::quick_settings_surface(
        &style, tiles, sliders,
    )?)
}

/// Notification material fill and border; opaque when transparency is reduced.
pub(crate) fn resolve_notification_material(
    theme: DesktopTheme,
    reduced_transparency: bool,
) -> ([u8; 4], [u8; 4]) {
    aurea_panel_raster::resolve_notification_material(color_scheme(theme), reduced_transparency)
}
