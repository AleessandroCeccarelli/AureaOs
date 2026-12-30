// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Which applications have windows open.

use aurea_compositor::service::window_bridge::placement::Cascade;

fn app(name: &str) -> Option<String> {
    Some(name.to_owned())
}

#[test]
fn an_application_remembers_where_its_last_window_went() {
    let mut cascade = Cascade::default();
    assert_eq!(cascade.last(&app("terminal")), None);
    cascade.opened(app("terminal"), (10, 10));
    cascade.opened(app("terminal"), (40, 40));
    assert_eq!(cascade.last(&app("terminal")), Some((40, 40)));
    assert_eq!(cascade.last(&app("files")), None);
}

#[test]
fn closing_the_last_window_forgets_the_application() {
    let mut cascade = Cascade::default();
    cascade.opened(app("terminal"), (10, 10));
    cascade.opened(app("terminal"), (40, 40));
    cascade.closed(&app("terminal"));
    assert_eq!(cascade.last(&app("terminal")), Some((40, 40)));
    cascade.closed(&app("terminal"));
    assert_eq!(cascade.last(&app("terminal")), None);
    assert_eq!(cascade.applications(), 0);
}

#[test]
fn windows_without_an_app_id_share_one_cascade() {
    let mut cascade = Cascade::default();
    cascade.opened(None, (5, 5));
    assert_eq!(cascade.last(&None), Some((5, 5)));
}

#[test]
fn closing_an_unknown_application_changes_nothing() {
    let mut cascade = Cascade::default();
    cascade.closed(&app("ghost"));
    assert_eq!(cascade.applications(), 0);
}
