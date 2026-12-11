// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Technology-independent context-menu command models and hit geometry.

use super::{DesktopPanelPlacement, DesktopPoint, DesktopRect};
use crate::menus::{MenuCommand, MenuCommandItem, MenuCommandState};

/// One actionable row in a desktop context menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DesktopContextMenuItem {
    command: MenuCommandItem,
    bounds: DesktopRect,
}

impl DesktopContextMenuItem {
    pub const fn command(self) -> MenuCommand {
        self.command.command
    }

    pub const fn state(self) -> MenuCommandState {
        self.command.state
    }

    pub const fn is_enabled(self) -> bool {
        self.command.is_enabled()
    }

    pub const fn bounds(self) -> DesktopRect {
        self.bounds
    }
}

/// Immutable geometry and semantic content for a context menu.
///
/// Menu content is supplied by the owning desktop/application service. The
/// API only assigns stable logical hit regions and does not infer capabilities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopContextMenuLayout {
    placement: DesktopPanelPlacement,
    items: Vec<DesktopContextMenuItem>,
}

impl DesktopContextMenuLayout {
    pub const WIDTH: u32 = 248;
    pub const ROW_HEIGHT: u32 = 36;
    pub const VERTICAL_PADDING: u32 = 8;
    pub const MAX_ITEMS: usize = 15;

    /// Compatibility desktop-background menu. New callers should supply the
    /// context-aware command model through `at_with_items`.
    pub fn at(anchor: DesktopPoint, output: DesktopRect) -> Option<Self> {
        const DEFAULT: [MenuCommandItem; 4] = [
            MenuCommandItem::new(MenuCommand::CreateFolder, true),
            MenuCommandItem::new(MenuCommand::SetAsWallpaper, true),
            MenuCommandItem::new(MenuCommand::OpenDisplaySettings, true),
            MenuCommandItem::new(MenuCommand::OpenPersonalization, true),
        ];
        Self::at_with_items(anchor, output, &DEFAULT)
    }

    /// Creates a menu from an explicit ordered command list.
    ///
    /// Empty menus, excessive item counts, arithmetic overflow and outputs
    /// that cannot contain the menu are rejected before geometry is published.
    pub fn at_with_items(
        anchor: DesktopPoint,
        output: DesktopRect,
        commands: &[MenuCommandItem],
    ) -> Option<Self> {
        if commands.is_empty() || commands.len() > Self::MAX_ITEMS {
            return None;
        }
        let row_count = u32::try_from(commands.len()).ok()?;
        let rows_height = Self::ROW_HEIGHT.checked_mul(row_count)?;
        let height = rows_height.checked_add(Self::VERTICAL_PADDING * 2)?;
        let placement = DesktopPanelPlacement::context_menu(anchor, output, Self::WIDTH, height)?;
        let origin = placement.bounds().origin();
        let first_row_y = origin.y.checked_add(Self::VERTICAL_PADDING as i32)?;
        let mut items = Vec::with_capacity(commands.len());
        for (index, command) in commands.iter().copied().enumerate() {
            let offset = i32::try_from(index).ok()?.checked_mul(Self::ROW_HEIGHT as i32)?;
            let row_origin = DesktopPoint::new(origin.x, first_row_y.checked_add(offset)?);
            let bounds = DesktopRect::new(row_origin, Self::WIDTH, Self::ROW_HEIGHT)?;
            items.push(DesktopContextMenuItem { command, bounds });
        }
        Some(Self { placement, items })
    }

    pub const fn placement(&self) -> DesktopPanelPlacement {
        self.placement
    }

    pub fn items(&self) -> &[DesktopContextMenuItem] {
        &self.items
    }

    /// Returns only an enabled command under the global logical pointer.
    pub fn command_at(&self, point: DesktopPoint) -> Option<MenuCommand> {
        self.items
            .iter()
            .find(|item| item.is_enabled() && item.bounds.contains(point))
            .map(|item| item.command())
    }

    pub fn contains(&self, point: DesktopPoint) -> bool {
        self.placement.bounds().contains(point)
    }
}

#[cfg(test)]
mod tests {
    use super::DesktopContextMenuLayout;
    use crate::{
        desktop::{DesktopPoint, DesktopRect},
        menus::{MenuCommand, MenuCommandItem},
    };

    fn output() -> DesktopRect {
        DesktopRect::new(DesktopPoint::new(100, 50), 1_000, 700).unwrap()
    }

    #[test]
    fn lays_out_default_commands_in_stable_order() {
        let menu = DesktopContextMenuLayout::at(DesktopPoint::new(300, 200), output()).unwrap();
        assert_eq!(menu.items().len(), 4);
        assert_eq!(menu.items()[1].command(), MenuCommand::SetAsWallpaper);
        assert_eq!(
            menu.command_at(DesktopPoint::new(310, 220)),
            Some(MenuCommand::CreateFolder)
        );
        assert_eq!(
            menu.command_at(DesktopPoint::new(310, 256)),
            Some(MenuCommand::SetAsWallpaper)
        );
    }

    #[test]
    fn lays_out_context_specific_dynamic_items() {
        let commands = [
            MenuCommandItem::new(MenuCommand::Paste, false),
            MenuCommandItem::new(MenuCommand::CreateFolder, true),
            MenuCommandItem::new(MenuCommand::Refresh, true),
        ];
        let menu = DesktopContextMenuLayout::at_with_items(
            DesktopPoint::new(300, 200),
            output(),
            &commands,
        )
        .unwrap();
        assert_eq!(menu.items().len(), 3);
        assert_eq!(menu.placement().bounds().height(), 124);
        assert_eq!(menu.command_at(DesktopPoint::new(310, 220)), None);
        assert_eq!(
            menu.command_at(DesktopPoint::new(310, 256)),
            Some(MenuCommand::CreateFolder)
        );
        assert_eq!(
            menu.command_at(DesktopPoint::new(310, 292)),
            Some(MenuCommand::Refresh)
        );
    }

    #[test]
    fn constrains_menu_to_the_selected_output() {
        let menu = DesktopContextMenuLayout::at(DesktopPoint::new(1_050, 720), output()).unwrap();
        let bounds = menu.placement().bounds();
        assert_eq!(bounds.origin(), DesktopPoint::new(852, 590));
        assert!(output().contains(bounds.origin()));
    }

    #[test]
    fn distinguishes_menu_padding_from_action_rows() {
        let menu = DesktopContextMenuLayout::at(DesktopPoint::new(300, 200), output()).unwrap();
        let origin = menu.placement().bounds().origin();
        assert!(menu.contains(origin));
        assert_eq!(menu.command_at(origin), None);
    }

    #[test]
    fn rejects_empty_oversized_and_unfittable_menus() {
        assert!(DesktopContextMenuLayout::at_with_items(
            DesktopPoint::new(10, 10),
            output(),
            &[]
        )
        .is_none());
        let too_many = [MenuCommandItem::new(MenuCommand::Copy, true); 13];
        assert!(DesktopContextMenuLayout::at_with_items(
            DesktopPoint::new(10, 10),
            output(),
            &too_many
        )
        .is_none());
        let small = DesktopRect::new(DesktopPoint::new(0, 0), 200, 500).unwrap();
        assert!(DesktopContextMenuLayout::at(DesktopPoint::new(10, 10), small).is_none());
    }
}
