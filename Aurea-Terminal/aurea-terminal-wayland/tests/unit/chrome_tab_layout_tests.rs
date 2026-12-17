use super::{TabHit, TabLayout, TabSpec};

fn specs(count: usize) -> Vec<TabSpec<u64>> {
    (0..count)
        .map(|index| TabSpec {
            id: index as u64 + 1,
            title: format!("tab {index}"),
            active: index == 0,
        })
        .collect()
}

#[test]
fn tabs_do_not_overlap_and_fit_wide_windows() {
    let layout = TabLayout::compute(&specs(3), 120);
    assert_eq!(layout.slots.len(), 3);
    for pair in layout.slots.windows(2) {
        assert!(pair[0].end < pair[1].start);
    }
    assert!(layout.new_tab_start > layout.slots[2].end);
}

#[test]
fn hit_testing_separates_activate_close_and_new_tab() {
    let tabs = specs(2);
    let layout = TabLayout::compute(&tabs, 100);
    let first = &layout.slots[0];
    assert_eq!(layout.hit(first.start + 1), TabHit::Activate(first.id));
    assert_eq!(layout.hit(first.close_column()), TabHit::Close(first.id));
    assert_eq!(layout.hit(layout.new_tab_start + 1), TabHit::NewTab);
    assert_eq!(layout.hit(0), TabHit::Nothing);
}

#[test]
fn narrow_windows_keep_minimum_tab_width() {
    let layout = TabLayout::compute(&specs(5), 30);
    assert!(layout.slots.iter().all(|slot| slot.end - slot.start >= 8));
}
