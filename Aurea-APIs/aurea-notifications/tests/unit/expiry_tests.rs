use std::time::Duration;

use aurea_desktop_api::notifications::{NotificationLifetime, NotificationUrgency};

use super::on_screen_time;

#[test]
fn critical_stays_and_others_time_out() {
    assert_eq!(
        on_screen_time(NotificationUrgency::Critical, NotificationLifetime::Short),
        None
    );
    assert_eq!(
        on_screen_time(
            NotificationUrgency::Normal,
            NotificationLifetime::SystemDefault
        ),
        Some(Duration::from_secs(8))
    );
    assert!(
        on_screen_time(NotificationUrgency::Normal, NotificationLifetime::Long)
            > on_screen_time(NotificationUrgency::Normal, NotificationLifetime::Short)
    );
}
