// SPDX-License-Identifier: GPL-3.0-or-later

use super::{FontFamilyPreference, TypographyController, TypographyProvider, TypographySnapshot};

fn default_snapshot() -> TypographySnapshot {
    TypographySnapshot::new(
        FontFamilyPreference::SystemDefault,
        "Noto Sans".to_owned(),
        1,
    )
    .expect("valid default family")
}

#[test]
fn rejects_empty_or_unresolved_family_names() {
    assert!(
        TypographySnapshot::new(FontFamilyPreference::SystemDefault, "  ".to_owned(), 1,).is_none()
    );
    assert!(
        TypographySnapshot::new(
            FontFamilyPreference::Family("Liberation Sans".to_owned()),
            "Noto Sans".to_owned(),
            2,
        )
        .is_none()
    );
}

#[test]
fn explicit_family_must_match_the_resolved_catalog_name() {
    let snapshot = TypographySnapshot::new(
        FontFamilyPreference::Family("Noto Sans".to_owned()),
        "Noto Sans".to_owned(),
        2,
    );
    assert!(snapshot.is_some());
}

#[test]
fn subscribers_receive_initial_and_updated_snapshots() {
    let controller = TypographyController::new(default_snapshot());
    let receiver = controller.subscribe();
    assert_eq!(receiver.recv().unwrap(), default_snapshot());

    let updated = TypographySnapshot::new(
        FontFamilyPreference::Family("Liberation Sans".to_owned()),
        "Liberation Sans".to_owned(),
        2,
    )
    .unwrap();
    assert!(controller.publish(updated.clone()));
    assert_eq!(receiver.recv().unwrap(), updated);
    assert_eq!(controller.snapshot(), updated);
}

#[test]
fn unchanged_snapshot_is_not_published_twice() {
    let initial = default_snapshot();
    let controller = TypographyController::new(initial.clone());
    let receiver = controller.subscribe();
    assert!(!controller.publish(initial));
    assert_eq!(receiver.try_iter().count(), 1);
}
