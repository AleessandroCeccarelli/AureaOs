// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! The `org.freedesktop.Notifications` methods.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use aurea_desktop_api::notifications::NotificationError;
use aurea_notifications::NotificationManager;
use zbus::fdo;
use zbus::message::Header;
use zbus::zvariant::OwnedValue;

use super::caller::NotificationCallerResolver;
use super::id_map::IdMap;
use super::request_mapping::{NotifyHints, map_notify};

pub(super) const SERVER_NAME: &str = "AureaOS Notifications";
pub(super) const SERVER_VENDOR: &str = "AureaOS";
pub(super) const SPEC_VERSION: &str = "1.2";

pub(super) struct NotificationsInterface {
    pub(super) manager: Arc<NotificationManager>,
    pub(super) resolver: Arc<dyn NotificationCallerResolver>,
    pub(super) ids: Arc<Mutex<IdMap>>,
}

fn hints_from(map: &HashMap<String, OwnedValue>) -> NotifyHints {
    NotifyHints {
        urgency: map
            .get("urgency")
            .and_then(|value| value.downcast_ref::<u8>().ok()),
        category: map
            .get("category")
            .and_then(|value| value.downcast_ref::<&str>().ok())
            .map(str::to_owned),
    }
}

fn sender_of(header: &Header<'_>) -> fdo::Result<String> {
    header
        .sender()
        .map(|sender| sender.as_str().to_owned())
        .ok_or_else(|| fdo::Error::Failed("the caller has no bus identity".to_owned()))
}

fn failure(error: NotificationError) -> fdo::Error {
    match error {
        NotificationError::RateLimited => {
            fdo::Error::LimitsExceeded("too many notifications".to_owned())
        }
        NotificationError::AccessDenied => fdo::Error::AccessDenied("not allowed".to_owned()),
        NotificationError::InvalidRequest => {
            fdo::Error::InvalidArgs("invalid notification".to_owned())
        }
        NotificationError::NotFound | NotificationError::Unavailable => {
            fdo::Error::Failed("notification service unavailable".to_owned())
        }
    }
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl NotificationsInterface {
    fn get_capabilities(&self) -> Vec<String> {
        // Markup is reduced to plain text and there is no sound or icon stage yet.
        vec!["body".to_owned(), "actions".to_owned()]
    }

    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        _app_name: String,
        replaces_id: u32,
        _app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        expire_timeout: i32,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<u32> {
        let sender = sender_of(&header)?;
        let mapped = map_notify(
            &summary,
            &body,
            &actions,
            &hints_from(&hints),
            expire_timeout,
        )
        .ok_or_else(|| fdo::Error::InvalidArgs("the summary is empty".to_owned()))?;
        // The application's own `app_name` is never trusted for identity.
        let source = self.resolver.source_for(&sender, mapped.category);
        let owner = source.app_id().to_owned();

        let replaced = (replaces_id != 0)
            .then(|| {
                self.ids
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .resolve_owned(replaces_id, &owner)
            })
            .flatten();
        if let Some(old) = &replaced {
            let _ = self.manager.dismiss_from(&source, old);
        }
        let id = self
            .manager
            .publish_from(&source, mapped.request, mapped.lifetime)
            .map_err(failure)?;
        let mut ids = self.ids.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(if replaced.is_some() {
            ids.rebind(replaces_id, id, &owner);
            replaces_id
        } else {
            ids.assign(id, &owner)
        })
    }

    fn close_notification(&self, id: u32, #[zbus(header)] header: Header<'_>) -> fdo::Result<()> {
        let sender = sender_of(&header)?;
        let source = self.resolver.source_for(
            &sender,
            aurea_desktop_api::notifications::NotificationCategory::General,
        );
        let target = self
            .ids
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .resolve_owned(id, source.app_id());
        // Closing an unknown or foreign id is silently ignored, as the spec allows.
        if let Some(target) = target {
            let _ = self.manager.dismiss_from(&source, &target);
        }
        Ok(())
    }

    fn get_server_information(&self) -> (String, String, String, String) {
        (
            SERVER_NAME.to_owned(),
            SERVER_VENDOR.to_owned(),
            env!("CARGO_PKG_VERSION").to_owned(),
            SPEC_VERSION.to_owned(),
        )
    }
}
