// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_desktop_api::application::{ApplicationContext, ApplicationServices};

#[test]
fn application_context_exposes_platform_neutral_services() {
    let context = ApplicationContext::new(ApplicationServices::new());
    assert_eq!(context.services(), &ApplicationServices::default());
}

#[test]
fn cloned_application_contexts_share_the_same_platform_neutral_contract() {
    let context = ApplicationContext::default();
    let clone = context.clone();
    assert_eq!(context, clone);
}
