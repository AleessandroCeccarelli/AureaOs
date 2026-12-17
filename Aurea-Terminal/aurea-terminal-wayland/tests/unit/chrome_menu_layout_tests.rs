use super::{MenuHit, MenuLayout};
use crate::MenuGroup;

fn layout() -> MenuLayout {
    MenuLayout::compute(|label| label.len() as f32 * 8.0)
}

#[test]
fn groups_follow_the_documented_order_without_overlap() {
    let layout = layout();
    let order: Vec<_> = layout.items.iter().map(|item| item.0).collect();
    assert_eq!(order, MenuGroup::ORDERED);
    for pair in layout.items.windows(2) {
        assert!(pair[0].2 <= pair[1].1);
    }
    assert!(layout.separator_x > layout.items[4].2);
}

#[test]
fn hit_testing_finds_groups_and_the_new_tab_button() {
    let layout = layout();
    let (group, left, right) = layout.items[1];
    assert_eq!(layout.hit((left + right) / 2.0), MenuHit::Group(group));
    assert_eq!(layout.hit(layout.new_tab_center_x), MenuHit::NewTab);
    assert_eq!(layout.hit(0.0), MenuHit::Nothing);
}
