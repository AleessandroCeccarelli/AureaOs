// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Shell/aurea-shell/src/desktop/dock/service_overflow.rs.
use super::ServiceOverflow;
use crate::desktop::dock::{SystemService, SystemServiceGroups, SystemServiceKind};

fn groups() -> SystemServiceGroups {
    SystemServiceGroups {
        visible: vec![SystemService {
            id: "usb:visible".into(),
            name: "USB drive".into(),
            kind: SystemServiceKind::Usb,
        }],
        overflow: vec![
            SystemService {
                id: "printer:office".into(),
                name: "Office printer".into(),
                kind: SystemServiceKind::Printer,
            },
            SystemService {
                id: "storage:backup".into(),
                name: "Backup disk".into(),
                kind: SystemServiceKind::RemovableStorage,
            },
        ],
    }
}

#[test]
fn only_overflow_entries_can_be_focused_or_activated() {
    let groups = groups();
    let mut panel = ServiceOverflow::default();
    panel.open();
    assert!(panel.focus(Some("printer:office"), &groups));
    assert_eq!(
        panel.activate_focused(&groups).map(|service| service.id),
        Some("printer:office".into())
    );
    // A visible (non-overflow) service cannot take focus. Moving focus to it
    // clears the previous focus, so `focus` reports a change.
    assert!(panel.focus(Some("usb:visible"), &groups));
    assert_eq!(panel.focused_service_id(), None);
    assert_eq!(panel.activate_focused(&groups), None);
    assert_eq!(panel.activate("usb:visible", &groups), None);
}

#[test]
fn closed_panel_cannot_activate_a_stale_service_identity() {
    let groups = groups();
    let mut panel = ServiceOverflow::default();
    panel.open();
    panel.focus(Some("storage:backup"), &groups);
    panel.close();
    assert_eq!(panel.activate_focused(&groups), None);
}

#[test]
fn toggling_the_panel_resets_keyboard_focus() {
    let groups = groups();
    let mut panel = ServiceOverflow::default();
    panel.toggle();
    panel.focus(Some("printer:office"), &groups);
    panel.toggle();
    assert!(!panel.is_open());
    assert_eq!(panel.focused_service_id(), None);
}
