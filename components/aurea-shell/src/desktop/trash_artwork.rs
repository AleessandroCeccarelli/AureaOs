// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Embedded SVG artwork for the desktop Trash.

use super::{DesktopTheme, TrashContentsState};

/// Returns the embedded SVG selected by the active theme and Trash contents.
///
/// The returned bytes are static resources compiled into Aurea Shell. The
/// presentation layer is responsible for decoding and drawing the SVG.
pub fn svg(theme: DesktopTheme, state: TrashContentsState) -> &'static [u8] {
    match (theme, state) {
        (DesktopTheme::Light, TrashContentsState::Empty) => {
            include_bytes!(
                "../../../../aurea-human-interfaces/icons/source/system/trash/light/trash-empty.svg"
            )
        }
        (DesktopTheme::Light, TrashContentsState::PartiallyFull) => {
            include_bytes!(
                "../../../../aurea-human-interfaces/icons/source/system/trash/light/trash-half.svg"
            )
        }
        (DesktopTheme::Light, TrashContentsState::Full) => {
            include_bytes!(
                "../../../../aurea-human-interfaces/icons/source/system/trash/light/trash-full.svg"
            )
        }
        (DesktopTheme::Dark, TrashContentsState::Empty) => {
            include_bytes!(
                "../../../../aurea-human-interfaces/icons/source/system/trash/dark/trash-empty.svg"
            )
        }
        (DesktopTheme::Dark, TrashContentsState::PartiallyFull) => {
            include_bytes!(
                "../../../../aurea-human-interfaces/icons/source/system/trash/dark/trash-half.svg"
            )
        }
        (DesktopTheme::Dark, TrashContentsState::Full) => {
            include_bytes!(
                "../../../../aurea-human-interfaces/icons/source/system/trash/dark/trash-full.svg"
            )
        }
    }
}

