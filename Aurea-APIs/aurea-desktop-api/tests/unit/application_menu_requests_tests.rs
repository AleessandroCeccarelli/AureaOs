// SPDX-License-Identifier: GPL-3.0-or-later

use aurea_desktop_api::{
    application::ApplicationId,
    application_menu_requests::{
        ApplicationMenuBarInvocation, ApplicationMenuBarRequest, ApplicationMenuBarRequestError,
    },
    menus::{ApplicationMenuBar, MenuCategory, MenuCommand, MenuCommandSource, MenuContext},
};

fn app_id() -> ApplicationId {
    ApplicationId::new("it.aureaos.text-editor").expect("valid application id")
}

#[test]
fn accepts_standard_application_menu_bar_with_canonical_categories() {
    let menu_bar = ApplicationMenuBar::standard(MenuContext {
        can_undo: true,
        can_copy: true,
        can_select_all: true,
        ..MenuContext::default()
    });
    let request = ApplicationMenuBarRequest::new(app_id(), menu_bar).expect("valid menu bar");

    assert_eq!(request.application().as_str(), "it.aureaos.text-editor");
    assert_eq!(
        request
            .menu_bar()
            .menus()
            .iter()
            .map(|menu| menu.category())
            .collect::<Vec<_>>(),
        MenuCategory::ORDER,
    );
    let edit = request
        .menu_bar()
        .menu(MenuCategory::Edit)
        .expect("Edit menu");
    assert!(
        edit.items()
            .any(|item| item.command == MenuCommand::Undo && item.is_enabled())
    );
    assert!(
        edit.items()
            .any(|item| item.command == MenuCommand::SelectAll && item.is_enabled())
    );
}

#[test]
fn menu_bar_invocation_preserves_owner_and_menu_bar_origin() {
    let invocation = ApplicationMenuBarInvocation::new(app_id(), MenuCommand::SelectAll);

    assert_eq!(invocation.application().as_str(), "it.aureaos.text-editor");
    assert_eq!(invocation.invocation().command, MenuCommand::SelectAll);
    assert_eq!(invocation.invocation().source, MenuCommandSource::MenuBar);
}

#[test]
fn standard_menu_bar_keeps_unsupported_commands_visible_but_disabled() {
    let request = ApplicationMenuBarRequest::new(
        app_id(),
        ApplicationMenuBar::standard(MenuContext::default()),
    )
    .expect("standard menu bar is structurally valid");

    let edit = request
        .menu_bar()
        .menu(MenuCategory::Edit)
        .expect("Edit menu");
    assert!(
        edit.items()
            .any(|item| { item.command == MenuCommand::Copy && !item.is_enabled() })
    );
}

#[test]
fn validation_error_contract_is_explicit_and_stable() {
    assert_ne!(
        ApplicationMenuBarRequestError::DuplicateCommand,
        ApplicationMenuBarRequestError::CommandInWrongCategory,
    );
}
