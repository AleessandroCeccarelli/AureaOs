use aurea_desktop_api::notifications::NotificationCategory;

use super::{NotificationSource, SYSTEM_APP_ID};

#[test]
fn applications_need_an_id_and_cannot_claim_the_system_identity() {
    assert!(NotificationSource::application("", NotificationCategory::General).is_none());
    assert!(NotificationSource::application(SYSTEM_APP_ID, NotificationCategory::System).is_none());
    let source =
        NotificationSource::application("org.aureaos.Terminal", NotificationCategory::General)
            .unwrap();
    assert!(!source.is_system());
    assert!(NotificationSource::system().is_system());
}
