// SPDX-License-Identifier: GPL-3.0-or-later

use aurea_desktop_api::{
    application::ApplicationId,
    application_menu_requests::ApplicationMenuBarRequest,
    desktop::ApplicationMenuBarController,
    menus::{ApplicationMenuBar, MenuContext},
};

fn request(id: &str) -> ApplicationMenuBarRequest {
    ApplicationMenuBarRequest::new(
        ApplicationId::new(id).expect("valid application id"),
        ApplicationMenuBar::standard(MenuContext::default()),
    )
    .expect("valid standard menu bar")
}

#[test]
fn publishes_and_clears_the_focused_application_menu() {
    let controller = ApplicationMenuBarController::new();
    assert!(controller.publish(Some(request("it.aureaos.editor"))));
    let first = controller.snapshot();
    assert_eq!(first.revision, 1);
    assert_eq!(
        first
            .request
            .as_ref()
            .map(|request| request.application().as_str()),
        Some("it.aureaos.editor"),
    );

    assert!(controller.publish(None));
    let cleared = controller.snapshot();
    assert_eq!(cleared.revision, 2);
    assert!(cleared.request.is_none());
}

#[test]
fn identical_publication_does_not_advance_revision() {
    let controller = ApplicationMenuBarController::new();
    let menu = Some(request("it.aureaos.editor"));
    assert!(controller.publish(menu.clone()));
    assert!(!controller.publish(menu));
    assert_eq!(controller.snapshot().revision, 1);
}

#[test]
fn switching_focused_application_replaces_owner_atomically() {
    let controller = ApplicationMenuBarController::new();
    controller.publish(Some(request("it.aureaos.editor")));
    assert!(controller.publish(Some(request("it.aureaos.terminal"))));

    let snapshot = controller.snapshot();
    assert_eq!(snapshot.revision, 2);
    assert_eq!(
        snapshot
            .request
            .as_ref()
            .map(|request| request.application().as_str()),
        Some("it.aureaos.terminal"),
    );
}
