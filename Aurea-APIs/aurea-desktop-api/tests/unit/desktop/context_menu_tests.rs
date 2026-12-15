// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/desktop/context_menu.rs.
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
        assert!(
            DesktopContextMenuLayout::at_with_items(DesktopPoint::new(10, 10), output(), &[])
                .is_none()
        );
        let too_many = [MenuCommandItem::new(MenuCommand::Copy, true); 16];
        assert!(
            DesktopContextMenuLayout::at_with_items(DesktopPoint::new(10, 10), output(), &too_many)
                .is_none()
        );
        let small = DesktopRect::new(DesktopPoint::new(0, 0), 200, 500).unwrap();
        assert!(DesktopContextMenuLayout::at(DesktopPoint::new(10, 10), small).is_none());
    }
