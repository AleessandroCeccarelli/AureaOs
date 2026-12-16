use super::{ClickCount, ClickTracker, MULTI_CLICK_INTERVAL_MS};

#[test]
fn quick_clicks_on_one_cell_count_up_and_wrap() {
    let mut tracker = ClickTracker::default();
    assert_eq!(tracker.press(1000, 3, 4), ClickCount::Single);
    assert_eq!(tracker.press(1100, 3, 4), ClickCount::Double);
    assert_eq!(tracker.press(1200, 3, 4), ClickCount::Triple);
    assert_eq!(tracker.press(1300, 3, 4), ClickCount::Single);
}

#[test]
fn slow_or_moved_clicks_start_over() {
    let mut tracker = ClickTracker::default();
    tracker.press(1000, 3, 4);
    assert_eq!(
        tracker.press(1000 + MULTI_CLICK_INTERVAL_MS + 1, 3, 4),
        ClickCount::Single
    );
    tracker.press(5000, 3, 4);
    assert_eq!(tracker.press(5050, 3, 5), ClickCount::Single);
}

#[test]
fn timestamps_may_wrap_around() {
    let mut tracker = ClickTracker::default();
    tracker.press(u32::MAX - 50, 0, 0);
    assert_eq!(tracker.press(100, 0, 0), ClickCount::Double);
}
