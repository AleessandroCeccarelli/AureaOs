use aurea_terminal_runtime::TerminalShortcutMap;

use super::DropdownLayout;
use crate::MenuGroup;
use crate::dropdown::entries_for;

fn layout() -> (DropdownLayout, Vec<crate::dropdown::DropdownEntry>) {
    let entries = entries_for(MenuGroup::Edit, &TerminalShortcutMap::default());
    (
        DropdownLayout::compute(&entries, (20, 44), |text| text.len() as f32 * 8.0),
        entries,
    )
}

#[test]
fn rows_stack_below_the_anchor_inside_the_card() {
    let (layout, entries) = layout();
    assert_eq!(layout.rows.len(), entries.len());
    assert!(layout.rows[0].0 > layout.y);
    let (top, height) = *layout.rows.last().unwrap();
    assert!(top + height < layout.y + layout.height);
    assert!(layout.width >= 220);
}

#[test]
fn hit_testing_finds_items_but_not_separators_or_outside() {
    let (layout, entries) = layout();
    let (copy_top, _) = layout.rows[0];
    assert_eq!(
        layout.item_at(&entries, 40.0, copy_top as f32 + 5.0),
        Some(0)
    );
    let index = entries
        .iter()
        .position(|entry| matches!(entry, crate::dropdown::DropdownEntry::Separator))
        .unwrap();
    let separator = layout.rows[index];
    assert_eq!(
        layout.item_at(&entries, 40.0, separator.0 as f32 + 2.0),
        None
    );
    assert_eq!(layout.item_at(&entries, 5.0, copy_top as f32), None);
}
