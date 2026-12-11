// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Desktop-item artwork selection based on semantic item state.

use aurea_desktop_api::desktop::{DesktopItem, DesktopItemKind, DesktopTrashState};

use super::{
    DesktopIconAssetDescriptor, DesktopIconRasterSize, DesktopIconTextureKey, DesktopTheme,
};

/// Resolves the approved Trash artwork for the current appearance and contents.
///
/// Other item kinds deliberately return no asset until their canonical artwork
/// has been approved and added to the generated asset pipeline.
pub(crate) fn desktop_icon_asset(
    item: &DesktopItem,
    theme: DesktopTheme,
    trash_contents: DesktopTrashState,
    output_scale: f64,
) -> Option<DesktopIconAssetDescriptor> {
    if !matches!(item.kind(), DesktopItemKind::Trash) {
        return None;
    }

    let (theme_name, state_name, asset_id) = match (theme, trash_contents) {
        (DesktopTheme::Light, DesktopTrashState::Empty) => {
            ("light", "empty", "system:trash:light:empty")
        }
        (DesktopTheme::Light, DesktopTrashState::PartiallyFull) => {
            ("light", "half", "system:trash:light:half")
        }
        (DesktopTheme::Light, DesktopTrashState::Full) => {
            ("light", "full", "system:trash:light:full")
        }
        (DesktopTheme::Dark, DesktopTrashState::Empty) => {
            ("dark", "empty", "system:trash:dark:empty")
        }
        (DesktopTheme::Dark, DesktopTrashState::PartiallyFull) => {
            ("dark", "half", "system:trash:dark:half")
        }
        (DesktopTheme::Dark, DesktopTrashState::Full) => ("dark", "full", "system:trash:dark:full"),
    };

    let pixel_size = DesktopIconRasterSize::for_scale(output_scale).pixels();
    Some(DesktopIconAssetDescriptor {
        key: DesktopIconTextureKey {
            asset_id,
            revision: 1,
            pixel_size,
        },
        relative_path: format!(
            "icons/generated/trash/trash-{theme_name}-{state_name}-{pixel_size}.rgba"
        ),
    })
}
