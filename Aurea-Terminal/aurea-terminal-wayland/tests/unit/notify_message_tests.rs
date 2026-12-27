use std::time::Duration;

use aurea_desktop_api::notifications::NotificationUrgency;

use super::{CommandReport, command_finished_request, format_duration};

#[test]
fn durations_read_naturally() {
    assert_eq!(format_duration(Duration::from_secs(45)), "45s");
    assert_eq!(format_duration(Duration::from_secs(185)), "3m 05s");
    assert_eq!(format_duration(Duration::from_secs(3720)), "1h 02m");
}

#[test]
fn failure_is_more_urgent_than_success() {
    let report = |exit_code| CommandReport {
        duration: Duration::from_secs(70),
        exit_code,
    };
    let ok = command_finished_request("Terminal 1", report(Some(0))).unwrap();
    assert_eq!(ok.title(), "Command finished");
    assert_eq!(ok.urgency(), NotificationUrgency::Low);
    assert_eq!(ok.body(), Some("Terminal 1 · took 1m 10s"));
    let bad = command_finished_request("Terminal 1", report(Some(127))).unwrap();
    assert_eq!(bad.title(), "Command failed");
    assert_eq!(bad.urgency(), NotificationUrgency::Normal);
    assert!(bad.body().unwrap().contains("127"));
    // A click on the notification runs the default action.
    assert_eq!(bad.actions().len(), 1);
    assert_eq!(bad.actions()[0].id(), "default");
}
