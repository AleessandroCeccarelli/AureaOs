use std::time::{Duration, Instant};

use super::LongCommandTracker;

#[test]
fn only_long_commands_are_reported() {
    let mut tracker = LongCommandTracker::<u32>::new(Duration::from_secs(10));
    let t0 = Instant::now();
    tracker.command_started(1, t0);
    assert_eq!(
        tracker.command_finished(1, Some(0), t0 + Duration::from_secs(3)),
        None
    );
    tracker.command_started(1, t0);
    let report = tracker
        .command_finished(1, Some(2), t0 + Duration::from_secs(30))
        .unwrap();
    assert_eq!(report.exit_code, Some(2));
    assert_eq!(report.duration, Duration::from_secs(30));
}

#[test]
fn finish_without_start_and_forgotten_tabs_are_ignored() {
    let mut tracker = LongCommandTracker::<u32>::new(Duration::ZERO);
    let t0 = Instant::now();
    assert_eq!(tracker.command_finished(1, None, t0), None);
    tracker.command_started(2, t0);
    tracker.forget(2);
    assert_eq!(tracker.command_finished(2, None, t0), None);
}
