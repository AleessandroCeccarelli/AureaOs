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
    let layout = TabLayout::compute(&specs(3), 1200.0);
    assert_eq!(layout.slots.len(), 3);
    for pair in layout.slots.windows(2) {
        assert!(pair[0].right < pair[1].left);
    }
}

#[test]
fn hit_testing_separates_activate_and_close() {
    let layout = TabLayout::compute(&specs(2), 1000.0);
    let first = &layout.slots[0];
    assert_eq!(layout.hit(first.left + 10.0), TabHit::Activate(first.id));
    assert_eq!(layout.hit(first.close_center_x()), TabHit::Close(first.id));
    assert_eq!(layout.hit(2.0), TabHit::Nothing);
}

#[test]
fn narrow_windows_keep_minimum_tab_width() {
    let layout = TabLayout::compute(&specs(5), 400.0);
    assert!(
        layout
            .slots
            .iter()
            .all(|slot| slot.right - slot.left >= 120.0)
    );
}
