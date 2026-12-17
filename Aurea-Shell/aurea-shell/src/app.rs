// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli
//
// Application startup and lifecycle entry point.

use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc;
use std::{
    fs,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::PathBuf,
    sync::Arc,
    thread::{self, JoinHandle},
};

use aurea_desktop_api::{
    CompositorCreateInfo, CompositorFactory, ShutdownSignal,
    accessibility::{AccessibilityController, AccessibilityProvider, AccessibilitySnapshot},
    appearance::{AppearanceController, AppearanceSnapshot},
    desktop::DockPresentationController,
    desktop_interaction::desktop_interaction_channel,
    display::DisplayColorController,
    input::{
        desktop_pointer_behavior_channel, pointer_settings_channel, touchpad_settings_channel,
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


/// Starts the authenticated per-user Clipboard IPC endpoint. Native app
/// identity comes from the immutable image manifest; Flatpak identity is
/// added only when a protected remote/key policy is installed.
fn start_clipboard_security_runtime(
    service: Arc<aurea_clipboard::ClipboardService>,
    consent: Arc<dyn aurea_desktop_api::application::PermissionConsent>,
) -> Result<crate::clipboard_security::ClipboardSecurityRuntime, ShellError> {
    let runtime_root = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .ok_or(ShellError::InitializationFailed("XDG_RUNTIME_DIR is unavailable"))?;
    let socket_directory = runtime_root.join("aureaos");
    // Do not chmod a path until its own inode has been inspected: doing so
    // before rejecting symlinks could change permissions on an attacker-chosen
    // target inside the user's runtime directory.
    match fs::create_dir(&socket_directory) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(_) => {
            return Err(ShellError::InitializationFailed(
                "Clipboard runtime directory is unavailable",
            ));
        }
    }
    let socket_metadata = fs::symlink_metadata(&socket_directory)
        .map_err(|_| ShellError::InitializationFailed("Clipboard runtime directory cannot be inspected"))?;
    if !socket_metadata.is_dir()
        || socket_metadata.file_type().is_symlink()
        || socket_metadata.uid() != unsafe { libc::geteuid() }
    {
        return Err(ShellError::InitializationFailed(
            "Clipboard runtime directory is not owned by the logged-in user",
        ));
    }
    if socket_metadata.mode() & 0o077 != 0 {
        fs::set_permissions(&socket_directory, fs::Permissions::from_mode(0o700))
            .map_err(|_| ShellError::InitializationFailed(
                "Clipboard runtime directory permissions could not be secured",
            ))?;
    }
    let secured_metadata = fs::symlink_metadata(&socket_directory)
        .map_err(|_| ShellError::InitializationFailed("Clipboard runtime directory cannot be rechecked"))?;
    if !secured_metadata.is_dir()
        || secured_metadata.file_type().is_symlink()
        || secured_metadata.uid() != unsafe { libc::geteuid() }
        || secured_metadata.mode() & 0o077 != 0
        || secured_metadata.dev() != socket_metadata.dev()
        || secured_metadata.ino() != socket_metadata.ino()
    {
        return Err(ShellError::InitializationFailed(
            "Clipboard runtime directory changed while being secured",
        ));
    }
    let socket_path = socket_directory.join("clipboard.sock");

    let state_root = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))
        .ok_or(ShellError::InitializationFailed("User state directory is unavailable"))?
        .join("aureaos/storage");
    let storage = aurea_storage_local::LocalStorageBackend::new(&state_root)
        .map_err(|_| ShellError::InitializationFailed("Clipboard permission storage is unavailable"))?;

    let sessions = Box::new(
        aurea_security::LogindUnixPeerSessionProvider::connect()
            .map_err(|_| ShellError::InitializationFailed("systemd-logind session authentication is unavailable"))?,
    );
    let native_catalog = Box::new(
        aurea_security::ImageInstalledApplicationCatalog::open()
            .map_err(|_| ShellError::InitializationFailed("trusted AureaOS application manifest is unavailable"))?,
    );
    let mut catalogs: Vec<Box<dyn aurea_security::TrustedInstalledApplicationCatalog>> =
        vec![native_catalog];
    match aurea_security::SystemFlatpakDeploymentSource::open_system_catalog() {
        Ok(catalog) => catalogs.push(Box::new(catalog)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            // No Flatpak origin policy is installed: Flatpak apps remain
            // unattributed rather than receiving an implicit remote trust.
        }
        Err(error) => {
            eprintln!("AureaOS: Flatpak application identity unavailable: {error}");
        }
    }
    let catalog = Box::new(
        aurea_security::CompositeTrustedInstalledApplicationCatalog::new(catalogs),
    );
    let applications: Box<dyn aurea_desktop_api::application::InstalledUnixApplicationResolver> =
        match aurea_security::SystemdCgroupUnitResolver::connect() {
            Ok(systemd) => Box::new(
                aurea_security::LinuxInstalledUnixApplicationResolver::new_with_systemd_resolver(
                    catalog,
                    systemd,
                ),
            ),
            Err(_) => Box::new(aurea_security::LinuxInstalledUnixApplicationResolver::new(catalog)),
        };

    crate::clipboard_security::ClipboardSecurityRuntime::start(
        socket_path,
        service,
        &storage,
        sessions,
        applications,
        consent,
    )
    .map_err(|error| {
        eprintln!("AureaOS: Clipboard security startup failed: {error}");
        ShellError::InitializationFailed("Authenticated Clipboard service could not start")
    })
}

/// Opens the user's durable storage backend for non-content preferences.
fn open_clipboard_preferences_store(
) -> Result<crate::clipboard_preferences_store::ClipboardPreferencesStore, ShellError> {
    let state_root = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))
        .ok_or(ShellError::InitializationFailed("User state directory is unavailable"))?
        .join("aureaos/storage");
    let storage = aurea_storage_local::LocalStorageBackend::new(&state_root)
        .map_err(|_| ShellError::InitializationFailed("Clipboard preference storage is unavailable"))?;
    crate::clipboard_preferences_store::ClipboardPreferencesStore::open(&storage)
        .map_err(|_| ShellError::InitializationFailed("Clipboard preferences could not be loaded"))
}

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
    let display_color = DisplayColorController::new();
    let accessibility = AccessibilityController::new(AccessibilitySnapshot::default());
    let appearance = AppearanceController::new(
        AppearanceSnapshot::default().apply_accessibility(&accessibility.snapshot()),
    );
    let dock_presentation = DockPresentationController::new();
    let dock_windows = aurea_desktop_api::desktop::DockWindowsController::default();
    let dock_previews = aurea_desktop_api::desktop::DockPreviewController::default();
    let dock_system_status = aurea_desktop_api::desktop::DockSystemStatusController::default();
    let tiling_settings = TilingSettingsController::default();
    let (touchpad_settings, touchpad_receiver) = touchpad_settings_channel();
    let (pointer_settings, pointer_receiver) = pointer_settings_channel();
    let (desktop_pointer_behavior, desktop_pointer_behavior_receiver) =
        desktop_pointer_behavior_channel();
    let text_services = aurea_text_services::TextServices::new();
    let clipboard_service = std::sync::Arc::new(aurea_clipboard::ClipboardService::new());
    // Install an explicitly session-only store for the initial desktop session.
    // History remains disabled by default; enabling persistent history requires
    // a separately approved durable backend and must never fall back to RAM.
    let clipboard_history_store =
        std::sync::Arc::new(aurea_clipboard::VolatileClipboardHistoryStore::new());
    if let Err(error) = clipboard_service.configure_history(
        aurea_desktop_api::clipboard::ClipboardHistoryPolicy::default(),
        clipboard_history_store,
    ) {
        eprintln!("AureaOS: clipboard history unavailable: {error:?}");
    }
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
    match open_clipboard_preferences_store() {
        Ok(store) => runtime.attach_clipboard_preferences_store(store),
        Err(error) => {
            eprintln!("AureaOS: Clipboard preferences unavailable; privacy-safe defaults remain active: {error}");
        }
    }
    runtime.attach_dock_windows_controller(dock_windows.clone());
    runtime.attach_permission_consent_adapter(
        permission_consent_adapter.clone(),
        permission_consent_controller,
    );
    // The listener must be live before the desktop reports ready, otherwise
    // first-party applications could start without their shared Clipboard API.
    let clipboard_security = start_clipboard_security_runtime(
        std::sync::Arc::clone(&clipboard_service),
        std::sync::Arc::new(permission_consent_adapter),
    )?;
    runtime.attach_clipboard_permission_administration(clipboard_security.permission_administration());
    runtime.attach_dock_preview_controller(dock_previews.clone());
    runtime.attach_dock_system_status_controller(dock_system_status.clone());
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
    let (text_insertion_controller, text_insertion_receiver) = text_insertion_channel();
    runtime.attach_text_insertion_controller(text_insertion_controller);
    let (interaction_sender, interaction_receiver) = desktop_interaction_channel();
    runtime.attach_permission_consent_presentation_controller(
        interaction_receiver.permission_consent_controller(),
    );
    let application_menus = interaction_sender.application_menu_controller();
    runtime.attach_application_menu_controller(application_menus.clone());
    let input_method_availability = interaction_receiver.input_method_availability_controller();
    runtime.attach_emoji_recents_controller(interaction_receiver.emoji_picker_recents_controller());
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
            interactions: interaction_sender,
            touchpad_settings: touchpad_receiver,
            pointer_settings: pointer_receiver,
            desktop_pointer_behavior: desktop_pointer_behavior_receiver,
            tiling_settings,
            text_insertion: text_insertion_receiver,
            clipboard: clipboard_service,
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
