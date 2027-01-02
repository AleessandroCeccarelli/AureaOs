// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli
//
// Application startup and lifecycle entry point.

use aurea_desktop_api::input::keyboard::KeyboardLayoutManager;
use std::sync::{Arc, mpsc};
use std::thread;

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

use self::worker_coordinator::CoordinatorUpdate;
use self::worker_protocol::RecoveryTicket;
use crate::config::ShellConfig;
use crate::error::ShellError;
use crate::event_bus::EventBus;
use crate::runtime::ShellRuntime;
use aurea_desktop_api::tiling::TilingSettingsController;

mod clipboard_services;
mod compositor_worker;
mod platform_services;
mod readiness;
mod shutdown;
mod system_surfaces;
mod text_services;
mod worker_context;
pub mod worker_coordinator;
pub mod worker_protocol;

pub use worker_context::CompositorWorkerContext;

/// Decision returned by the Shell-owned compositor recovery policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TeardownRecoveryDecision {
    /// Retry the exact blocked phase and generation reported by the worker.
    Retry,
    /// Keep all worker-owned resources quarantined and wait for another
    /// externally coordinated decision. This is never treated as success.
    KeepBlocked,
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
    let entry = move |dependencies, mut context: worker_context::CompositorWorkerContext| {
        let mut compositor = compositor_factory.create(dependencies)?;

        // Publish readiness only after the compositor runtime is initialized.
        let display_name = compositor
            .display_name()
            .filter(|name| !name.is_empty())
            .ok_or_else(|| {
                std::io::Error::other("compositor did not publish a display identity")
            })?;
        context.signal_ready(display_name)?;

        if !context.wait_for_start() {
            return Ok(());
        }

        compositor.run(context.legacy_shutdown_signal())
    };

    run_with_shutdown_handler_and_keyboard_manager_and_entry(
        config,
        keyboard_layout_manager,
        register_shutdown_handler,
        entry,
        |_, _| TeardownRecoveryDecision::KeepBlocked,
    )
}

/// Starts the Shell around a concrete runtime entry constructed on its owner thread.
///
/// The entry receives the existing transitional dependency bundle and the
/// worker lifecycle capability. It must construct the runtime, publish its
/// actual display identity, wait for the Shell start gate and dispatch until
/// shutdown, all on the compositor worker thread.
pub fn run_with_compositor_entry(
    config: ShellConfig,
    keyboard_layout_manager: Option<Arc<dyn KeyboardLayoutManager>>,
    entry: impl FnOnce(
        aurea_desktop_api::CompositorCreateInfo,
        CompositorWorkerContext,
    ) -> std::io::Result<()>
    + Send
    + 'static,
) -> Result<(), ShellError> {
    run_with_shutdown_handler_and_keyboard_manager_and_entry(
        config,
        keyboard_layout_manager,
        |handler| ctrlc::set_handler(handler).is_ok(),
        entry,
        |_, _| TeardownRecoveryDecision::KeepBlocked,
    )
}

/// Starts a concrete compositor entry with an explicit teardown recovery policy.
///
/// The policy runs on the Shell owner thread after the ordinary desktop event
/// loop has stopped. It receives only a bounded diagnostic and a typed ticket;
/// no compositor resource or hardware handle crosses the thread boundary.
pub fn run_with_compositor_entry_and_recovery(
    config: ShellConfig,
    keyboard_layout_manager: Option<Arc<dyn KeyboardLayoutManager>>,
    entry: impl FnOnce(
        aurea_desktop_api::CompositorCreateInfo,
        CompositorWorkerContext,
    ) -> std::io::Result<()>
    + Send
    + 'static,
    mut recovery_policy: impl FnMut(RecoveryTicket, &str) -> TeardownRecoveryDecision,
) -> Result<(), ShellError> {
    run_with_shutdown_handler_and_keyboard_manager_and_entry(
        config,
        keyboard_layout_manager,
        |handler| ctrlc::set_handler(handler).is_ok(),
        entry,
        move |ticket, diagnostic| recovery_policy(ticket, diagnostic),
    )
}

fn run_with_shutdown_handler_and_keyboard_manager_and_entry(
    config: ShellConfig,
    keyboard_layout_manager: Option<Arc<dyn KeyboardLayoutManager>>,
    register_shutdown_handler: impl FnOnce(Box<dyn FnMut() + Send + 'static>) -> bool,
    entry: impl FnOnce(
        aurea_desktop_api::CompositorCreateInfo,
        CompositorWorkerContext,
    ) -> std::io::Result<()>
    + Send
    + 'static,
    mut recovery_policy: impl FnMut(RecoveryTicket, &str) -> TeardownRecoveryDecision,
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
    // Retain the manager for the full Shell lifetime: it owns the logind
    // signal worker and closes/joins it only after the runtime has stopped.
    let permission_manager =
        match crate::system_permissions::SystemPermissionManager::start(Arc::new(
            permission_consent_adapter.clone(),
        )) {
            Ok(mut manager) => {
                runtime.attach_permission_broker(manager.broker());
                runtime.attach_permission_administration(
                    manager.administration(),
                    manager.session_id().to_owned(),
                );
                if let Some(events) = manager.take_session_removed_events() {
                    runtime.attach_permission_session_removed_events(events);
                }
                Some(manager)
            }
            Err(error) => {
                eprintln!("AureaOS: application permission broker unavailable: {error}");
                None
            }
        };
    // Shield shares the exact session-wide permission authority owned by Shell.
    // It is started only when that authority is available; no local fallback broker is created.
    let (shield_settings_controller, shield_settings_receiver) =
        aurea_desktop_api::security::shield_settings_channel();
    let compositor_shield_settings = shield_settings_controller.clone();
    let shield_services = permission_manager.as_ref().and_then(|manager| {
        match crate::shield_services::ShieldServicesManager::start(manager.broker()) {
            Ok(services) => Some(Arc::new(std::sync::Mutex::new(services))),
            Err(error) => {
                eprintln!("AureaOS: Shield service unavailable: {error}");
                None
            }
        }
    });
    if let Some(services) = shield_services.as_ref() {
        let status = services
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .status_controller();
        let compositor_shield_status = status.clone();
        runtime.attach_shield_status_controller(status);
        runtime.attach_shield_settings(
            shield_settings_controller,
            shield_settings_receiver,
            Arc::clone(services),
        );
    }
    runtime.attach_dock_preview_controller(dock_previews.clone());
    runtime.attach_dock_system_status_controller(dock_system_status.clone());
    runtime.attach_dock_favorites_controller(dock_favorites.clone());
    runtime.attach_application_catalog_controller(applications.clone());
    platform_services::attach_network_and_bluetooth(&mut runtime);
    runtime.set_application_catalog(crate::desktop::ApplicationCatalog::discover());
    let (event_bus, receiver) = EventBus::new();
    platform_services::attach_power_service(&mut runtime);
    text_services::attach(&mut runtime);
    let clipboard_service =
        clipboard_services::attach(&mut runtime);
    let (text_insertion_controller, text_insertion_receiver) = text_insertion_channel();
    runtime.attach_text_insertion_controller(text_insertion_controller);
    let (interaction_sender, interaction_receiver) = desktop_interaction_channel();
    runtime.attach_keyboard_shortcut_settings_controller(
        interaction_receiver.keyboard_shortcut_settings_controller(),
    );
    runtime.attach_permission_consent_presentation_controller(
        interaction_receiver.permission_consent_controller(),
    );
    system_surfaces::attach(&mut runtime, &interaction_receiver, &applications);
    platform_services::attach_push_service(&mut runtime);
    let application_menus = interaction_sender.application_menu_controller();
    runtime.attach_application_menu_controller(application_menus.clone());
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
    let (start_sender, start_receiver) = mpsc::sync_channel(0);
    let (worker_protocol, shell_protocol) = worker_protocol::channel();
    let mut worker_coordinator = worker_coordinator::WorkerCoordinator::new(shell_protocol);

    let compositor_info = CompositorCreateInfo {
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
        clipboard: clipboard_service,
        shield_settings: shield_services.as_ref().map(|_| compositor_shield_settings),
        shield_status: shield_services.as_ref().map(|_| compositor_shield_status),
    };
    // The legacy field bundle remains isolated in this adapter until each
    // domain has moved to its owning service contract. The worker itself now
    // accepts a runtime-independent entry point and owns only lifecycle gates.
    let worker_entry =
        move |context: worker_context::CompositorWorkerContext| entry(compositor_info, context);
    let compositor_thread = thread::spawn(move || {
        compositor_worker::run(
            worker_entry,
            server_shutdown,
            server_bus,
            ready_sender,
            start_receiver,
            worker_protocol,
        )
    });

    // Do not continue until compositor initialization has completed.
    let (display_name, compositor_thread) =
        readiness::await_compositor_ready(ready_receiver, compositor_thread)?;
    runtime.set_display_name(display_name);

    if let Err(error) = runtime.start() {
        drop(start_sender);
        let _ = compositor_thread.join();
        return Err(error);
    }

    println!("Starting {}...", config.name);

    let shutdown_bus = event_bus.clone();

    let handler = Box::new(move || {
        shutdown::request_shutdown(&shutdown_bus);
    });

    if !register_shutdown_handler(handler) {
        let runtime_result = runtime.stop();

        drop(start_sender);

        let compositor_result = shutdown::join_compositor_thread(compositor_thread);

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

        let compositor_result = shutdown::join_compositor_thread(compositor_thread);

        runtime_result?;
        compositor_result?;

        return Err(ShellError::InitializationFailed(
            "Compositor stopped during startup",
        ));
    }

    let runtime_result = runtime.run_event_loop_with_accessibility(
        receiver,
        interaction_receiver,
        &accessibility,
        appearance,
    );

    // Wake the compositor, then wait for its typed terminal outcome.
    // A blocked report is deliberately non-terminal: never join or discard
    // the worker while it may still own Runtime, Display or Session resources.
    shutdown.request_shutdown();

    loop {
        match worker_coordinator.wait_for_update() {
            CoordinatorUpdate::Pending => continue,
            CoordinatorUpdate::TeardownBlocked { ticket, diagnostic } => {
                eprintln!(
                    "Compositor teardown blocked at {:?} generation {}: {}",
                    ticket.phase, ticket.generation, diagnostic
                );
                match recovery_policy(ticket, &diagnostic) {
                    TeardownRecoveryDecision::Retry => {
                        worker_coordinator.request_retry(ticket).map_err(|error| {
                            ShellError::Compositor(std::io::Error::other(format!(
                                "unable to deliver compositor recovery command: {error:?}"
                            )))
                        })?;
                    }
                    TeardownRecoveryDecision::KeepBlocked => {
                        // The policy has explicitly declined a retry. The worker,
                        // coordinator and all owner-thread resources remain alive.
                    }
                }
            }
            CoordinatorUpdate::TeardownComplete => break,
            CoordinatorUpdate::Failed { ticket, diagnostic } => {
                let compositor_result = shutdown::join_compositor_thread(compositor_thread);
                runtime_result?;
                compositor_result?;
                return Err(ShellError::Compositor(std::io::Error::other(format!(
                    "compositor worker reported terminal failure {:?}: {}",
                    ticket, diagnostic
                ))));
            }
            CoordinatorUpdate::WorkerDisconnected => {
                let compositor_result = shutdown::join_compositor_thread(compositor_thread);
                runtime_result?;
                compositor_result?;
                return Err(ShellError::InitializationFailed(
                    "Compositor worker disconnected before reporting teardown completion",
                ));
            }
        }
    }

    let compositor_result = shutdown::join_compositor_thread(compositor_thread);

    runtime_result?;
    compositor_result?;

    // Shield must drain its authenticated IPC clients and stop before the
    // session permission authority is dropped.
    if let Some(services) = shield_services.as_ref() {
        services
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .stop()?;
    }

    // Shell reaches Stopped only after the compositor worker has returned
    // successfully from its terminal teardown path.
    runtime.complete_shutdown()?;

    Ok(())
}
