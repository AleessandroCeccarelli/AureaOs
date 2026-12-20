// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Who is calling `Notify`: the bus sender is resolved to a verified installed
//! application by the platform. Callers that cannot be verified (a script, a
//! command-line tool such as `notify-send`) are still served, but under one
//! shared unverified identity with its own rate limit, never under a name they
//! chose.

use std::sync::Arc;

use aurea_desktop_api::notifications::NotificationCategory;
use aurea_notifications::NotificationSource;
use aurea_security::LinuxSessionBusCallerResolver;

/// Application id used for callers the platform could not attribute.
pub const UNVERIFIED_APP_ID: &str = "org.aureaos.UnverifiedNotifier";

/// Resolves a D-Bus unique sender to a notification source.
pub trait NotificationCallerResolver: Send + Sync {
    fn source_for(&self, sender: &str, category: NotificationCategory) -> NotificationSource;
}

/// Production resolver backed by the platform's bus caller resolver.
pub struct PlatformCallerResolver {
    resolver: LinuxSessionBusCallerResolver,
}

impl PlatformCallerResolver {
    pub fn new(resolver: LinuxSessionBusCallerResolver) -> Arc<Self> {
        Arc::new(Self { resolver })
    }
}

impl NotificationCallerResolver for PlatformCallerResolver {
    fn source_for(&self, sender: &str, category: NotificationCategory) -> NotificationSource {
        self.resolver
            .resolve(sender)
            .ok()
            .and_then(|application| {
                NotificationSource::application(application.application_id().as_str(), category)
            })
            .unwrap_or_else(|| unverified(category))
    }
}

/// The shared identity of unverified callers.
pub fn unverified(category: NotificationCategory) -> NotificationSource {
    NotificationSource::application(UNVERIFIED_APP_ID, category)
        .expect("the unverified notifier id is a valid application id")
}

/// Serves every caller under the shared unverified identity. Used when the
/// platform identity sources (logind, installed-application manifest) are not
/// available, for example on a development machine.
pub struct UnverifiedCallerResolver;

impl NotificationCallerResolver for UnverifiedCallerResolver {
    fn source_for(&self, _sender: &str, category: NotificationCategory) -> NotificationSource {
        unverified(category)
    }
}
