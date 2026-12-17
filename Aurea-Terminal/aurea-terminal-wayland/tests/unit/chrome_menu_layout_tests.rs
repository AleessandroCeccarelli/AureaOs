use super::{MenuHit, MenuLayout};
use crate::MenuGroup;

#[test]
fn groups_follow_the_documented_order_without_overlap() {
    let layout = MenuLayout::compute();
    let order: Vec<_> = layout.items.iter().map(|item| item.0).collect();
    assert_eq!(order, MenuGroup::ORDERED);
    for pair in layout.items.windows(2) {
        assert!(pair[0].2 < pair[1].1);
    }
}

#[test]
fn hit_testing_finds_groups_and_the_new_tab_button() {
    let layout = MenuLayout::compute();
    let (group, start, _) = layout.items[1];
    assert_eq!(layout.hit(start + 1), MenuHit::Group(group));
    assert_eq!(layout.hit(layout.new_tab_start + 1), MenuHit::NewTab);
    assert_eq!(layout.hit(0), MenuHit::Nothing);
}
