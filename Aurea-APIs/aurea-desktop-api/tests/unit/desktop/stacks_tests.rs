// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/desktop/stacks.rs.
use super::super::{
        DesktopItem, DesktopItemId, DesktopItemKind, DesktopPosition, StackGrouping,
    };
    use super::build_stacks;

    fn file(id: &str, uri: &str) -> DesktopItem {
        DesktopItem::new(
            DesktopItemId::new(id).unwrap(),
            id,
            DesktopItemKind::File { uri: uri.into() },
            DesktopPosition::default(),
        )
    }

    #[test]
    fn groups_multiple_files_by_extension_without_moving_them() {
        let items = vec![
            file("one", "file:///home/user/a.pdf"),
            file("two", "file:///home/user/b.PDF"),
        ];
        let stacks = build_stacks(&items, StackGrouping::ByExtension, |_| false);
        assert_eq!(stacks.len(), 1);
        assert_eq!(stacks[0].label(), ".pdf");
        assert_eq!(stacks[0].items().len(), 2);
        assert_eq!(items.len(), 2);
    }

    #[test]
    fn category_grouping_combines_different_image_extensions() {
        let items = vec![
            file("one", "file:///home/user/a.png"),
            file("two", "file:///home/user/b.jpeg"),
        ];
        let stacks = build_stacks(&items, StackGrouping::ByCategory, |_| false);
        assert_eq!(stacks.len(), 1);
        assert_eq!(stacks[0].label(), "Immagini");
    }

    #[test]
    fn singletons_and_excluded_files_remain_individual_entries() {
        let items = vec![
            file("one", "file:///home/user/a.png"),
            file("two", "file:///home/user/b.png"),
            file("three", "file:///home/user/c.png"),
        ];
        let excluded = DesktopItemId::new("three").unwrap();
        let stacks = build_stacks(&items, StackGrouping::ByExtension, |id| id == &excluded);
        assert_eq!(stacks.len(), 1);
        assert_eq!(stacks[0].items().len(), 2);
    }
