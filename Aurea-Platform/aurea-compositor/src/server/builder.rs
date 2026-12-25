// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wayland server construction and backend initialization.

use aurea_desktop_api::text_services::TextInsertionReceiver;
use aurea_desktop_api::{
    desktop::DockPresentationController,
    desktop_interaction::DesktopInteractionSender,
    display::DisplayColorController,
    input::{
        DesktopPointerBehaviorCommand, PenSettingsCommand, PointerSettingsCommand,
        TouchpadGestureProfileCommand, TouchpadSettingsCommand, TouchscreenCommand,
    },
    tiling::TilingSettingsController,
};
use std::{os::unix::net::UnixStream, sync::mpsc::Receiver};

use std::{
    io,
    os::fd::AsFd,
    sync::{Arc, Mutex},
};

use calloop::EventLoop;
use wayland_server::Display;

#[cfg(feature = "drm")]
use crate::drm::{DrmSession, device::DrmDevice};

#[cfg(feature = "drm")]
use crate::input::pointing::AppliedTouchpadSettings;

use crate::{AureaCompositor, CompositorSessionServices};

use super::{
    display_events::register_display_events, socket::register_wayland_socket, state::WaylandState,
};
#[cfg(feature = "drm")]
use super::udev_events::device_inventory::DeviceInventoryManager;

#[cfg(feature = "drm")]
use super::session_events::register_session_events;

/// Builds and initializes the Wayland server.
///
/// This function owns the complete startup sequence. The returned event loop
/// and state are transferred to `WaylandServer` for runtime execution.
#[expect(
    clippy::too_many_arguments,
    reason = "The startup composition root explicitly receives each independently owned service, event receiver and optional DRM resource; grouping these would obscure lifecycle ownership and cfg-specific dependencies."
)]
pub(super) fn build(
    socket_name: &str,
    #[cfg(feature = "drm")] drm_session: Option<DrmSession>,
    #[cfg(feature = "drm")] drm_device: Option<DrmDevice>,
    display_color: DisplayColorController,
    dock_presentation: DockPresentationController,
    dock_windows: aurea_desktop_api::desktop::DockWindowsController,
    dock_previews: aurea_desktop_api::desktop::DockPreviewController,
    dock_system_status: aurea_desktop_api::desktop::DockSystemStatusController,
    dock_favorites: aurea_desktop_api::desktop::DockFavoritesController,
    applications: aurea_desktop_api::desktop::DesktopApplicationsController,
    desktop_interactions: DesktopInteractionSender,
    touchpad_settings_receiver: Receiver<TouchpadSettingsCommand>,
    touchpad_gesture_profiles_receiver: Receiver<TouchpadGestureProfileCommand>,
    pointer_settings_receiver: Receiver<PointerSettingsCommand>,
    pen_settings_receiver: Receiver<PenSettingsCommand>,
    touchscreen_receiver: Receiver<TouchscreenCommand>,
    desktop_pointer_behavior_receiver: Receiver<DesktopPointerBehaviorCommand>,
    tiling_settings: TilingSettingsController,
    text_insertion_receiver: Option<TextInsertionReceiver>,
    clipboard: Option<Arc<dyn aurea_desktop_api::clipboard::ClipboardProvider>>,
    wallpaper_preferences_sink: Option<
        Arc<dyn aurea_desktop_api::desktop::WallpaperPreferencesSink>,
    >,
) -> io::Result<(EventLoop<'static, WaylandState>, WaylandState)> {
    let event_loop = EventLoop::<WaylandState>::try_new().map_err(io::Error::other)?;

    let display = Display::<AureaCompositor>::new().map_err(io::Error::other)?;
    let mut display_handle = display.handle();
    let compositor = AureaCompositor::new(
        &display_handle,
        CompositorSessionServices {
            desktop_interactions,
            dock_presentation,
            dock_windows,
            dock_previews,
            dock_system_status,
            dock_favorites,
            applications,
            tiling_settings,
            clipboard_provider: clipboard,
            wallpaper_preferences_sink,
        },
    );

    // Create the Shell input-method capability as a private connected socket pair.
    // The compositor endpoint is registered directly with this Display; it is
    // never exposed through the public Wayland listening socket.
    let (trusted_shell_stream, trusted_compositor_stream) = UnixStream::pair()?;
    let disconnected_clients = Arc::new(Mutex::new(Vec::new()));
    let trusted_client_state =
        super::client::AureaClientState::new(Arc::clone(&disconnected_clients));
    let trusted_client = display_handle
        .insert_client(trusted_compositor_stream, Arc::new(trusted_client_state))
        .map_err(io::Error::other)?;
    compositor.authorize_trusted_input_method_client(trusted_client.id().clone());

    #[cfg(feature = "drm")]
    let session_active = drm_session
        .as_ref()
        .map(DrmSession::is_active)
        .unwrap_or(true);

    #[cfg(feature = "drm")]
    let mut drm_devices = crate::drm::device_manager::DrmDeviceManager::new();

    #[cfg(feature = "drm")]
    if let Some(device) = drm_device {
        drm_devices.register(device).map_err(io::Error::other)?;
    }

    #[cfg(not(feature = "drm"))]
    let _ = (
        touchpad_settings_receiver,
        touchpad_gesture_profiles_receiver,
        pointer_settings_receiver,
        pen_settings_receiver,
        touchscreen_receiver,
        desktop_pointer_behavior_receiver,
    );

    #[cfg(feature = "drm")]
    let (display_configuration_handle, display_configuration_receiver) =
        super::display_configuration::request_channel();

    #[cfg(feature = "drm")]
    let initial_display_color_adjustment = display_color.adjustment();

    let mut state = WaylandState {
        display,
        compositor,
        clients: vec![trusted_client],
        trusted_input_method_connection: Some(trusted_shell_stream),
        text_insertion_receiver,
        disconnected_clients,
        error: None,
        display_color,
        #[cfg(feature = "drm")]
        last_display_color_adjustment: initial_display_color_adjustment,
        #[cfg(feature = "drm")]
        touchpad_settings_receiver,
        #[cfg(feature = "drm")]
        touchpad_gesture_profiles_receiver,
        #[cfg(feature = "drm")]
        pointer_settings_receiver,
        #[cfg(feature = "drm")]
        pen_settings_receiver,
        #[cfg(feature = "drm")]
        touchscreen_receiver,
        #[cfg(feature = "drm")]
        desktop_pointer_behavior_receiver,
        #[cfg(feature = "drm")]
        desktop_pointer_behavior_store:
            crate::input::pointing::DesktopPointerBehaviorStore::default(),
        #[cfg(feature = "drm")]
        native_tablet_protocol: super::tablet::NativeTabletProtocol::default(),
        #[cfg(feature = "drm")]
        pending_tablet_publications: std::collections::VecDeque::new(),
        #[cfg(feature = "drm")]
        pending_tablet_pad_events: std::collections::VecDeque::new(),
        #[cfg(feature = "drm")]
        pending_tablet_pad_publications: std::collections::VecDeque::new(),
        #[cfg(feature = "drm")]
        linux_input_devices: aurea_input_linux::LinuxInputDeviceRegistry::new(),
        #[cfg(feature = "drm")]
        applied_touchpad_settings: AppliedTouchpadSettings::default(),
        #[cfg(feature = "drm")]
        native_input_instances: std::collections::HashMap::new(),
        #[cfg(feature = "drm")]
        native_input_sequences: std::collections::HashMap::new(),
        #[cfg(feature = "drm")]
        native_input_generation_highwater: std::collections::HashMap::new(),
        #[cfg(feature = "drm")]
        keyboard_identifications: std::collections::HashMap::new(),
        #[cfg(feature = "drm")]
        keyboard_persistent_identities: std::collections::HashMap::new(),
        #[cfg(feature = "drm")]
        native_xkb_keyboards: std::collections::HashMap::new(),
        #[cfg(feature = "drm")]
        native_xkb_seat: None,
        #[cfg(feature = "drm")]
        native_keyboard_seat: aurea_input::KeyboardSeatState::new(),

        #[cfg(feature = "drm")]
        drm_session,

        #[cfg(feature = "drm")]
        drm_devices,

        #[cfg(feature = "drm")]
        drm_display_identities: crate::drm::identity_registry::DrmDisplayIdentityRegistry::new(),

        #[cfg(feature = "drm")]
        display_inventory: super::display_inventory::DisplayInventory::new(),

        #[cfg(feature = "drm")]
        pending_display_configuration: None,

        #[cfg(feature = "drm")]
        display_configuration_handle,

        #[cfg(feature = "drm")]
        display_configuration_receiver,

        #[cfg(feature = "drm")]
        kms_output_routes: std::collections::HashMap::new(),

        #[cfg(feature = "drm")]
        drm_surfaces: std::collections::HashMap::new(),

        #[cfg(feature = "drm")]
        smithay_outputs: crate::drm::output_registry::SmithayOutputRegistry::new(),

        #[cfg(feature = "drm")]
        gbm_devices: aurea_kms::GbmDeviceManager::new(),

        #[cfg(feature = "drm")]
        drm_notifiers: std::collections::HashMap::new(),

        #[cfg(feature = "drm")]
        loop_handle: None,

        #[cfg(feature = "drm")]
        session_active,

        #[cfg(feature = "drm")]
        gpu_manager: crate::gpu::GpuManager::new(),

        #[cfg(feature = "drm")]
        drm_device_registry: aurea_drm::DrmDeviceRegistry::new(),

        #[cfg(feature = "drm")]
        udev_inventory: DeviceInventoryManager::default(),

        #[cfg(feature = "gles")]
        gles_backends: std::collections::HashMap::new(),
    };

    state.compositor.initialize_keyboard()?;
    state.compositor.initialize_pointer()?;

    let loop_handle = event_loop.handle();

    #[cfg(feature = "drm")]
    {
        state.loop_handle = Some(loop_handle.clone());

        if let Some(session) = state.drm_session.as_ref() {
            super::input::register_input_backend(&loop_handle, session)?;
        }
    }

    // Register Udev monitoring and obtain the initial DRM inventory.
    #[cfg(feature = "drm")]
    if let Some(seat) = state.drm_session.as_ref().map(DrmSession::seat) {
        let initial_devices = super::udev_events::register_udev_events(&loop_handle, &seat)?;

        for (node, path) in initial_devices {
            state
                .drm_device_registry
                .register(node, path.clone())
                .map_err(io::Error::other)?;

            state
                .gpu_manager
                .register_device(path.clone())
                .map_err(io::Error::other)?;

            match crate::gpu::discover_gpu_selection_metadata(&path) {
                Ok(metadata) => {
                    if let Err(error) = state.gpu_manager.set_selection_metadata(&path, metadata) {
                        eprintln!(
                            "AureaOS: unable to store GPU selection metadata for {}: {error}",
                            path.display()
                        );
                    }
                }
                Err(error) => {
                    eprintln!(
                        "AureaOS: GPU selection hints unavailable for {}: {error}",
                        path.display()
                    );
                }
            }

            state.udev_inventory.register(node, path);
        }
    }

    #[cfg(feature = "drm")]
    eprintln!(
        "AureaOS startup: udev inventory ready; discovered_drm_devices={}",
        state.udev_inventory.len()
    );

    // Apply the same primary-GPU policy during initial startup as during
    // later device removal. Without this, the initial inventory has no
    // selected primary until a hotplug/removal event happens.
    #[cfg(feature = "drm")]
    let _ = state.gpu_manager.select_primary_by_policy();

    // Open every discovered device that can be acquired through the active
    // seat. A secondary GPU may be render-only or unavailable for KMS, so
    // failures here do not prevent the primary compositor from starting.
    #[cfg(feature = "drm")]
    if state.session_active
        && let Some(session) = state.drm_session.as_mut()
    {
        let discovered = state.udev_inventory.snapshot();

        for (node, path) in discovered {
            if state.drm_devices.contains(node) {
                continue;
            }

            let device = match DrmDevice::open(session, &path) {
                Ok(device) => device,
                Err(error) => {
                    eprintln!(
                        "AureaOS: unable to open discovered DRM device {node} at {}: {error}",
                        path.display()
                    );
                    continue;
                }
            };

            match device.node() {
                Ok(opened_node) if opened_node == node => {}
                Ok(opened_node) => {
                    eprintln!(
                        "AureaOS: refusing DRM device at {}: Udev identified {node}, but the opened descriptor identifies {opened_node}",
                        path.display()
                    );
                    continue;
                }
                Err(error) => {
                    eprintln!(
                        "AureaOS: unable to verify DRM device identity for {} ({node}): {error}",
                        path.display()
                    );
                    continue;
                }
            }

            if let Err(error) = state.drm_devices.register(device) {
                eprintln!("AureaOS: unable to register DRM device {node}: {error}");
            }
        }
    }

    #[cfg(feature = "drm")]
    eprintln!(
        "AureaOS startup: DRM acquisition complete; opened_devices={}",
        state.drm_devices.iter().count()
    );

    // Initialize GBM independently for every opened DRM device.
    #[cfg(feature = "drm")]
    super::gbm_lifecycle::initialize_gbm_devices(&mut state);

    #[cfg(feature = "drm")]
    eprintln!(
        "AureaOS startup: GBM initialization complete; gbm_devices={}",
        state.gbm_devices.len()
    );

    // Initialize the sole hardware renderer: Smithay GLES2/EGL on active DRM/GBM devices.
    #[cfg(feature = "gles")]
    super::gles_lifecycle::initialize_gles_backends(&mut state);

    #[cfg(feature = "drm")]
    eprintln!(
        "AureaOS startup: GLES2/EGL initialization complete; renderers={}",
        state.gles_backends.len()
    );

    // Publish only outputs with retained native KMS presentation surfaces.
    #[cfg(feature = "drm")]
    super::output_lifecycle::initialize_outputs(&mut state)?;

    #[cfg(feature = "drm")]
    eprintln!(
        "AureaOS startup: native output initialization complete; active_outputs={} smithay_presenters={}",
        state.compositor.output_manager().active_output_count(),
        state.smithay_outputs.iter().count()
    );

    // Publish registered outputs as Wayland globals.
    state
        .compositor
        .publish_wayland_outputs(&display_handle)
        .map_err(io::Error::other)?;

    #[cfg(feature = "drm")]
    if state.session_active {
        let nodes = state
            .drm_devices
            .iter()
            .map(|(node, _)| *node)
            .collect::<Vec<_>>();
        for node in nodes {
            super::smithay_output_lifecycle::initialize_device_outputs(&mut state, node)?;
        }
    }

    // Publish the initial inventory only after native presenters have been
    // initialized, so the public display service never advertises an output
    // that failed the KMS/GLES presentation setup.
    #[cfg(feature = "drm")]
    state
        .display_inventory
        .reconcile_manager(state.compositor.output_manager())
        .map_err(io::Error::other)?;

    #[cfg(feature = "drm")]
    state
        .compositor
        .sync_display_identity_registry(&state.drm_display_identities);

    // A DRM compositor with an active display must start with a valid,
    // visible pointer location. Do not silently boot at (0, 0), which may be
    // outside a negative-origin or rearranged monitor layout.
    let active_outputs = state.compositor.output_manager().active_output_count();
    let pointer_centered = state.compositor.center_pointer_on_primary_output();
    if active_outputs > 0 && !pointer_centered {
        return Err(io::Error::other(
            "AureaOS: active display outputs are available, but the Wayland pointer could not be placed on the primary output",
        ));
    }
    // center_pointer_on_primary_output starts the native-cursor warm-up after
    // output publication. The same path is reused by hotplug and session resume.

    eprintln!(
        "AureaOS pointer: startup capability ready; active_outputs={} centered={}",
        active_outputs, pointer_centered
    );

    // Register the listening socket and incoming client handling.
    register_wayland_socket(&loop_handle, socket_name)?;

    // Register native session activation and pause events.
    #[cfg(feature = "drm")]
    if let Some(session) = state.drm_session.as_mut() {
        register_session_events(&loop_handle, session)?;
    }

    // Register DRM device events with the same lifecycle helper used by hotplug.
    // VBlank completion must follow one path for initial and newly opened devices.
    #[cfg(feature = "drm")]
    {
        let nodes = state
            .drm_devices
            .iter()
            .map(|(node, _)| *node)
            .collect::<Vec<_>>();

        for node in nodes {
            super::udev_events::device::register_device_notifier(&mut state, node)?;
        }
    }

    #[cfg(feature = "drm")]
    state.compositor.set_desktop_double_click_interval_ms(
        state
            .desktop_pointer_behavior_store
            .settings()
            .double_click_interval_ms(),
    );

    // Register the Wayland display fd for client dispatch.
    let display_fd = state
        .display
        .backend()
        .poll_fd()
        .as_fd()
        .try_clone_to_owned()?;

    register_display_events(&loop_handle, display_fd)?;

    Ok((event_loop, state))
}
