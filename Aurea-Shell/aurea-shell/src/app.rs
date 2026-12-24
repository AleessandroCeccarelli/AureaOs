// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli
//
// Application startup and lifecycle entry point.

use aurea_desktop_api::input::keyboard::KeyboardLayoutManager;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, mpsc};
use std::thread::{self, JoinHandle};

use aurea_desktop_api::{
    CompositorCreateInfo, CompositorFactory, ShutdownSignal,
    accessibility::{AccessibilityController, AccessibilityProvider, AccessibilitySnapshot},
    appearance::{AppearanceController, AppearanceSnapshot},
    desktop::DockPresentationController,
    desktop_interaction::desktop_interaction_channel,
    display::DisplayColorController,
    input::{
        desktop_pointer_behavior_channel, pen_settings_channel, pointer_settings_channel,
        touchpad_gesture_profile_channel, touchpad_settings_channel, touchscreen_channel,
    },
    text_services::text_insertion_channel,
};

use crate::config::ShellConfig;
use crate::error::ShellError;
use crate::event::ShellEvent;
use crate::event_bus::EventBus;
use crate::input_method::InputMethodClient;
use crate::runtime::ShellRuntime;
use aurea_desktop_api::tiling::TilingSettingsController;

/// Requests runtime shutdown through the event bus.
fn request_shutdown(event_bus: &EventBus) {
    let _ = event_bus.publish(ShellEvent::ShutdownRequested);
}

/// Joins the compositor thread and translates its result into a shell error.
fn join_compositor_thread(
    compositor_thread: JoinHandle<std::io::Result<()>>,
) -> Result<(), ShellError> {
    match compositor_thread.join() {
        Ok(result) => result.map_err(ShellError::Compositor),
        Err(_) => Err(ShellError::CompositorThreadPanicked),
    }
}

/// Starts the Aurea Shell application using the system Ctrl-C handler.
pub fn run(
    config: ShellConfig,
    compositor_factory: impl CompositorFactory,
) -> Result<(), ShellError> {
    run_with_shutdown_handler(config, compositor_factory, |handler| {
        ctrlc::set_handler(handler).is_ok()
    })
}

/// Runs the application with an injectable shutdown handler registration.
///
/// Keeping handler registration injectable makes the application lifecycle
/// testable without installing a process-global Ctrl-C handler.
fn run_with_shutdown_handler(
    config: ShellConfig,
    compositor_factory: impl CompositorFactory,
    register_shutdown_handler: impl FnOnce(Box<dyn FnMut() + Send + 'static>) -> bool,
) -> Result<(), ShellError> {
    run_with_shutdown_handler_and_keyboard_manager(
        config,
        compositor_factory,
        None,
        register_shutdown_handler,
    )
}

/// Starts the Shell with the session's shared keyboard layout service.
pub fn run_with_keyboard_layout_manager(
    config: ShellConfig,
    compositor_factory: impl CompositorFactory,
    keyboard_layout_manager: Option<Arc<dyn KeyboardLayoutManager>>,
) -> Result<(), ShellError> {
    run_with_shutdown_handler_and_keyboard_manager(
        config,
        compositor_factory,
        keyboard_layout_manager,
        |handler| ctrlc::set_handler(handler).is_ok(),
    )
}

fn run_with_shutdown_handler_and_keyboard_manager(
    config: ShellConfig,
    compositor_factory: impl CompositorFactory,
    keyboard_layout_manager: Option<Arc<dyn KeyboardLayoutManager>>,
    register_shutdown_handler: impl FnOnce(Box<dyn FnMut() + Send + 'static>) -> bool,
) -> Result<(), ShellError> {
    let display_color = DisplayColorController::new();
    let accessibility = AccessibilityController::new(AccessibilitySnapshot::default());
    let appearance = AppearanceController::new(
        AppearanceSnapshot::default().apply_accessibility(&accessibility.snapshot()),
    );
    let dock_presentation = DockPresentationController::new();
    let dock_windows = aurea_desktop_api::desktop::DockWindowsController::default();
    let dock_previews = aurea_desktop_api::desktop::DockPreviewController::default();
    let dock_system_status = aurea_desktop_api::desktop::DockSystemStatusController::default();
    let dock_favorites = aurea_desktop_api::desktop::DockFavoritesController::default();
    let applications = aurea_desktop_api::desktop::DesktopApplicationsController::default();
    let tiling_settings = TilingSettingsController::default();
    let (touchpad_settings, touchpad_receiver) = touchpad_settings_channel();
    let (touchpad_gesture_profiles, touchpad_gesture_profiles_receiver) =
        touchpad_gesture_profile_channel();
    let (pointer_settings, pointer_receiver) = pointer_settings_channel();
    let (pen_settings, pen_receiver) = pen_settings_channel();
    let (touchscreen, touchscreen_receiver) = touchscreen_channel();
    let (desktop_pointer_behavior, desktop_pointer_behavior_receiver) =
        desktop_pointer_behavior_channel();
    let text_services = aurea_text_services::TextServices::new();
    let clipboard_service = std::sync::Arc::new(aurea_clipboard::ClipboardService::new());
    let (permission_consent_adapter, permission_consent_controller) =
        crate::permission_consent::ShellPermissionConsent::new();
    let mut runtime = ShellRuntime::with_controllers_and_dock_and_tiling(
        display_color.clone(),
        touchpad_settings,
        pointer_settings,
        desktop_pointer_behavior,
        dock_presentation.clone(),
        tiling_settings.clone(),
    );
    if let Some(manager) = keyboard_layout_manager {
        runtime.attach_keyboard_layout_manager(manager);
    }
    runtime.attach_pen_settings_controller(pen_settings);
    runtime.attach_touchscreen_controller(touchscreen);
    runtime.attach_touchpad_gesture_profile_controller(touchpad_gesture_profiles);
    runtime.attach_dock_windows_controller(dock_windows.clone());
    runtime.attach_permission_consent_adapter(
        permission_consent_adapter.clone(),
        permission_consent_controller,
    );
    runtime.attach_dock_preview_controller(dock_previews.clone());
    runtime.attach_dock_system_status_controller(dock_system_status.clone());
    runtime.attach_dock_favorites_controller(dock_favorites.clone());
    runtime.attach_application_catalog_controller(applications.clone());
    runtime.set_application_catalog(crate::desktop::ApplicationCatalog::discover());
    match aurea_system_status::NetworkManagerMonitor::start() {
        Ok(monitor) => runtime.attach_network_monitor(monitor),
        Err(error) => {
            eprintln!("AureaOS: NetworkManager status monitor unavailable: {error}");
        }
    }
    match aurea_system_status::BluetoothServiceMonitor::start() {
        Ok(monitor) => runtime.attach_bluetooth_monitor(monitor),
        Err(error) => {
            eprintln!("AureaOS: BlueZ status monitor unavailable: {error}");
        }
    }
    match aurea_system_status::BluetoothInventoryMonitor::start() {
        Ok(monitor) => runtime.attach_bluetooth_inventory_monitor(monitor),
        Err(error) => {
            eprintln!("AureaOS: Bluetooth inventory monitor unavailable: {error}");
        }
    }
    match aurea_system_status::BluetoothCommandService::start() {
        Ok(service) => runtime.attach_bluetooth_command_service(service),
        Err(error) => {
            eprintln!("AureaOS: Bluetooth controls unavailable: {error}");
        }
    }
    let (pairing_broker, pairing_agent_client) = aurea_system_status::PairingRequestBroker::new();
    runtime.attach_bluetooth_pairing_broker(pairing_broker);
    let bluetooth_service_permissions =
        aurea_system_status::BluetoothServicePermissionController::default();
    runtime.attach_bluetooth_service_permissions(bluetooth_service_permissions.clone());
    match aurea_system_status::BluetoothPairingAgentService::start(
        pairing_agent_client,
        bluetooth_service_permissions,
    ) {
        Ok(service) => runtime.attach_bluetooth_pairing_agent(service),
        Err(error) => {
            eprintln!("AureaOS: Bluetooth pairing agent unavailable: {error}");
        }
    }
    let (event_bus, receiver) = EventBus::new();
    match aurea_power_manager::transport::dbus::start_in_process() {
        Ok((handle, power_receiver)) => runtime.attach_power_service(power_receiver, handle),
        Err(error) => {
            eprintln!("AureaOS: Power1 service unavailable; power actions remain disabled: {error}")
        }
    }
    runtime.attach_text_services(text_services);
    runtime.attach_clipboard_service(std::sync::Arc::clone(&clipboard_service));
    match crate::clipboard_history::ClipboardHistoryPreferencesStore::for_current_user()
        .map_err(|error| error.to_string())
        .and_then(|store| {
            crate::clipboard_history::ClipboardHistorySession::start(
                std::sync::Arc::clone(&clipboard_service),
                store,
            )
            .map_err(|error| format!("{error:?}"))
        }) {
        Ok(history) => runtime.attach_clipboard_history(std::sync::Arc::new(history)),
        Err(error) => eprintln!("AureaOS: Clipboard History unavailable: {error}"),
    }
    match crate::clipboard_ipc::ClipboardIpcSession::start(
        std::sync::Arc::clone(&clipboard_service),
        std::sync::Arc::new(permission_consent_adapter.clone()),
    ) {
        Ok(session) => runtime.attach_clipboard_ipc(session),
        Err(error) => {
            eprintln!("AureaOS: Clipboard application endpoint unavailable: {error}");
        }
    }
    let (text_insertion_controller, text_insertion_receiver) = text_insertion_channel();
    runtime.attach_text_insertion_controller(text_insertion_controller);
    let (interaction_sender, interaction_receiver) = desktop_interaction_channel();
    runtime.attach_keyboard_shortcut_settings_controller(
        interaction_receiver.keyboard_shortcut_settings_controller(),
    );
    runtime.attach_permission_consent_presentation_controller(
        interaction_receiver.permission_consent_controller(),
    );
    // System notifications: one manager per session, reachable by every
    // application through org.freedesktop.Notifications on the session bus and
    // shown as toasts on the right of the screen by the compositor.
    {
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
        let bus = match crate::notification_bus::NotificationBusSession::start(
            std::sync::Arc::clone(&manager),
            crate::notification_bus::platform::platform_caller_resolver(),
        ) {
            Ok(session) => Some(session),
            Err(error) => {
                eprintln!("AureaOS: notification service unavailable on the session bus: {error}");
                None
            }
        };
        runtime.attach_notification_service(manager, toasts, bus);
        runtime.attach_notification_center(
            interaction_receiver.notification_center_controller(),
            names,
        );
        runtime.attach_quick_tiles(interaction_receiver.quick_tiles_controller());
        // One audio and one display service for both the keys and the sliders.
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
        runtime
            .attach_notification_settings(interaction_receiver.notification_settings_controller());
    }
    match crate::push_bus::PushBusSession::start() {
        Ok(session) => runtime.attach_push_service(session),
        Err(error) => {
            eprintln!("AureaOS: push distributor unavailable on the session bus: {error}");
        }
    }
    let application_menus = interaction_sender.application_menu_controller();
    runtime.attach_application_menu_controller(application_menus.clone());
    let input_method_availability = interaction_receiver.input_method_availability_controller();
    runtime.attach_emoji_recents_controller(interaction_receiver.emoji_picker_recents_controller());
    runtime
        .attach_clipboard_history_panel(interaction_receiver.clipboard_history_panel_controller());
    interaction_sender
        .active_locale_controller()
        .set(config.locale.language_tag());
    runtime
        .desktop_state_mut()
        .settings
        .set_locale(config.locale);

    let shutdown = ShutdownSignal::new();
    let server_shutdown = shutdown.clone();
    let server_bus = event_bus.clone();

    let (ready_sender, ready_receiver) = mpsc::sync_channel(0);
    let (trusted_input_method_sender, trusted_input_method_receiver) = mpsc::sync_channel(1);
    let (start_sender, start_receiver) = mpsc::sync_channel(0);

    let compositor_thread = thread::spawn(move || {
        // Create the compositor inside its owning thread.
        let mut compositor = compositor_factory.create(CompositorCreateInfo {
            application_menus,
            display_color,
            dock_presentation,
            dock_windows,
            dock_previews,
            dock_system_status,
            dock_favorites,
            applications,
            interactions: interaction_sender,
            touchpad_settings: touchpad_receiver,
            touchpad_gesture_profiles: touchpad_gesture_profiles_receiver,
            pointer_settings: pointer_receiver,
            pen_settings: pen_receiver,
            touchscreen: touchscreen_receiver,
            desktop_pointer_behavior: desktop_pointer_behavior_receiver,
            tiling_settings,
            text_insertion: text_insertion_receiver,
            clipboard: clipboard_service.clone(),
        })?;

        // Transfer the private input-method capability before reporting readiness.
        let trusted_connection = compositor.take_trusted_input_method_connection();
        trusted_input_method_sender
            .send(trusted_connection)
            .map_err(|_| std::io::Error::other("Shell input-method receiver was dropped"))?;

        // Report readiness only after successful initialization.
        ready_sender
            .send(())
            .map_err(|_| std::io::Error::other("Shell startup was cancelled"))?;

        // Wait until the shell runtime and shutdown handler are ready.
        if start_receiver.recv().is_err() {
            return Ok(());
        }

        // Convert a compositor panic into a shutdown event before
        // allowing the panic to propagate to the joining thread.
        let result = panic::catch_unwind(AssertUnwindSafe(|| compositor.run(&server_shutdown)));

        // Every compositor termination must release the shell runtime.
        request_shutdown(&server_bus);

        match result {
            Ok(result) => result,
            Err(payload) => panic::resume_unwind(payload),
        }
    });

    // Wait for compositor initialization.
    if ready_receiver.recv().is_err() {
        return match compositor_thread.join() {
            Ok(Err(error)) => Err(ShellError::Compositor(error)),
            Ok(Ok(())) => Err(ShellError::InitializationFailed(
                "Compositor stopped before startup",
            )),
            Err(_) => Err(ShellError::CompositorThreadPanicked),
        };
    }

    // Keep the one-shot private capability alive for the Shell session. The
    // Wayland input-method client dispatcher is connected in the next layer.
    let trusted_input_method_connection = match trusted_input_method_receiver.recv() {
        Ok(connection) => connection,
        Err(_) => {
            // Do not detach the compositor worker if capability handoff fails.
            shutdown.request_shutdown();
            drop(start_sender);
            let compositor_result = join_compositor_thread(compositor_thread);
            compositor_result?;
            return Err(ShellError::InitializationFailed(
                "Trusted input-method capability handoff failed",
            ));
        }
    };
    if let Err(error) = runtime.start() {
        drop(start_sender);
        let _ = compositor_thread.join();
        return Err(error);
    }

    println!("Starting {}...", config.name);

    let shutdown_bus = event_bus.clone();

    let handler = Box::new(move || {
        request_shutdown(&shutdown_bus);
    });

    if !register_shutdown_handler(handler) {
        let runtime_result = runtime.stop();

        drop(start_sender);

        let compositor_result = join_compositor_thread(compositor_thread);

        runtime_result?;
        compositor_result?;

        return Err(ShellError::InitializationFailed(
            "Failed to register shutdown handler",
        ));
    }

    if start_sender.send(()).is_err() {
        let runtime_result = runtime.stop();

        shutdown.request_shutdown();

        drop(start_sender);

        let compositor_result = join_compositor_thread(compositor_thread);

        runtime_result?;
        compositor_result?;

        return Err(ShellError::InitializationFailed(
            "Compositor stopped during startup",
        ));
    }

    let trusted_connection = match trusted_input_method_connection {
        Some(connection) => connection,
        None => {
            let _ = runtime.stop();
            shutdown.request_shutdown();
            let compositor_result = join_compositor_thread(compositor_thread);
            compositor_result?;
            return Err(ShellError::InitializationFailed(
                "Compositor did not provide the trusted input-method connection",
            ));
        }
    };

    // The compositor is now dispatching Wayland requests, so the private
    // client's initial registry roundtrip can complete safely.
    let input_method_client =
        match InputMethodClient::spawn(trusted_connection, input_method_availability) {
            Ok(client) => client,
            Err(error) => {
                let _ = runtime.stop();
                shutdown.request_shutdown();
                let compositor_result = join_compositor_thread(compositor_thread);
                compositor_result?;
                return Err(ShellError::Compositor(error));
            }
        };

    runtime.attach_input_method_client(input_method_client);

    let runtime_result = runtime.run_event_loop_with_accessibility(
        receiver,
        interaction_receiver,
        &accessibility,
        appearance,
    );

    // Stop the private client before tearing down the compositor display.
    runtime.stop_input_method_client();

    // Always request compositor shutdown before joining its thread.
    shutdown.request_shutdown();

    let compositor_result = join_compositor_thread(compositor_thread);

    runtime_result?;
    compositor_result?;

    Ok(())
}
