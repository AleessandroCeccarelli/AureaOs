// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Session wiring for notifications, Quick Settings and hardware OSD controls.

use aurea_desktop_api::desktop::DesktopApplicationsController;
use aurea_desktop_api::desktop_interaction::DesktopInteractionReceiver;

use crate::runtime::ShellRuntime;

/// Connects the session-owned notification and system-surface services.
///
/// The notification manager remains a single session service. Its toast,
/// center, Quick Settings and hardware-key projections share the controllers
/// created by the desktop interaction channel.
pub(super) fn attach(
    runtime: &mut ShellRuntime,
    interaction_receiver: &DesktopInteractionReceiver,
    applications: &DesktopApplicationsController,
) {
    let toasts = interaction_receiver.notification_toast_controller();
    let names: std::sync::Arc<dyn crate::notification_toasts::ApplicationNames> =
        std::sync::Arc::new(crate::notification_toasts::CatalogApplicationNames::new(
            applications.clone(),
        ));
    let sink = std::sync::Arc::new(crate::notification_toasts::ToastSink::new(
        toasts.clone(),
        std::sync::Arc::clone(&names),
    ));
    let manager = std::sync::Arc::new(aurea_notifications::NotificationManager::new(
        aurea_notifications::NotificationConfig::default(),
        sink,
        std::sync::Arc::new(aurea_notifications::SystemClock),
    ));
    let bus = match runtime.permission_broker() {
        Some(broker) => match crate::notification_bus::platform::platform_caller_resolver(broker) {
            Ok(resolver) => match crate::notification_bus::NotificationBusSession::start(
                std::sync::Arc::clone(&manager),
                resolver,
            ) {
                Ok(session) => Some(session),
                Err(error) => {
                    eprintln!("AureaOS: notification service unavailable on the session bus: {error}");
                    None
                }
            },
            Err(error) => {
                eprintln!("AureaOS: notification identity authorization unavailable: {error}");
                None
            }
        },
        None => {
            eprintln!("AureaOS: notification service disabled because the permission broker is unavailable");
            None
        }
    };
    runtime.attach_notification_service(manager, toasts, bus);
    runtime
        .attach_notification_center(interaction_receiver.notification_center_controller(), names);
    runtime.attach_quick_tiles(interaction_receiver.quick_tiles_controller());

    // Hardware keys and Quick Settings sliders share the same backends.
    let volume: std::sync::Arc<dyn aurea_system_status::VolumeBackend> =
        std::sync::Arc::new(aurea_system_status::WpctlVolume::new());
    let display: std::sync::Arc<dyn aurea_system_status::BrightnessBackend> =
        std::sync::Arc::new(aurea_system_status::SysfsBacklight::new());
    runtime.attach_hardware_keys(
        interaction_receiver.hardware_key_controller(),
        volume.clone(),
        display.clone(),
        interaction_receiver.osd_controller(),
    );
    runtime.attach_quick_sliders(
        interaction_receiver.quick_sliders_controller(),
        volume,
        display,
    );
    runtime.attach_notification_settings(interaction_receiver.notification_settings_controller());
    runtime.attach_shield_settings_page(interaction_receiver.shield_settings_page_controller());
}
