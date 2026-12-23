// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! State shared by Calloop event callbacks.

use std::{
    io,
    sync::{Arc, Mutex},
};

#[cfg(feature = "drm")]
use aurea_desktop_api::display::DisplayColorAdjustment;
use aurea_desktop_api::display::DisplayColorController;
#[cfg(feature = "drm")]
use aurea_desktop_api::input::{
    DesktopPointerBehaviorCommand, PenSettingsCommand, PointerSettingsCommand,
    TouchpadSettingsCommand, TouchpadGestureProfileCommand, TouchscreenCommand,
};
use aurea_desktop_api::text_services::TextInsertionReceiver;
#[cfg(feature = "drm")]
use std::sync::mpsc::Receiver;

#[cfg(feature = "drm")]
use crate::input::pointing::{AppliedTouchpadSettings, DesktopPointerBehaviorStore};

#[cfg(feature = "drm")]
use std::{collections::HashMap, path::PathBuf};

#[cfg(feature = "drm")]
use smithay::backend::drm::DrmNode;

#[cfg(feature = "drm")]
use calloop::{LoopHandle, RegistrationToken};

use wayland_server::{Client, Display, backend::ClientId};

use crate::AureaCompositor;

#[cfg(feature = "drm")]
use crate::{
    drm::{
        DrmSession, device_manager::DrmDeviceManager, gbm::GbmDeviceManager,
        identity_registry::DrmDisplayIdentityRegistry, output_registry::SmithayOutputRegistry,
        registry::DrmDeviceRegistry, surfaces::DrmSurfaceManager,
    },
    gles::GlesBackend,
    gpu::GpuManager,
};

/// Runtime state accessed by the server event loop.
pub(super) struct WaylandState {
    pub(super) display: Display<AureaCompositor>,
    pub(super) compositor: AureaCompositor,
    pub(super) clients: Vec<Client>,
    /// Private Shell endpoint for the compositor-authorized input-method client.
    pub(super) trusted_input_method_connection: Option<std::os::unix::net::UnixStream>,
    /// Bounded Shell-to-Compositor text insertion requests.
    pub(super) text_insertion_receiver: Option<TextInsertionReceiver>,
    pub(super) disconnected_clients: Arc<Mutex<Vec<ClientId>>>,
    pub(super) error: Option<io::Error>,

    /// Shared shell-owned output color policy, sampled by the render path.
    pub(super) display_color: DisplayColorController,
    /// Last color policy rendered to the physical outputs; changes schedule a new frame.
    #[cfg(feature = "drm")]
    pub(super) last_display_color_adjustment: DisplayColorAdjustment,
    #[cfg(feature = "drm")]
    pub(super) touchpad_settings_receiver: Receiver<TouchpadSettingsCommand>,
    #[cfg(feature = "drm")]
    pub(super) touchpad_gesture_profiles_receiver: Receiver<TouchpadGestureProfileCommand>,
    #[cfg(feature = "drm")]
    pub(super) pointer_settings_receiver: Receiver<PointerSettingsCommand>,
    #[cfg(feature = "drm")]
    pub(super) pen_settings_receiver: Receiver<PenSettingsCommand>,
    #[cfg(feature = "drm")]
    pub(super) touchscreen_receiver: Receiver<TouchscreenCommand>,
    #[cfg(feature = "drm")]
    pub(super) desktop_pointer_behavior_receiver: Receiver<DesktopPointerBehaviorCommand>,
    #[cfg(feature = "drm")]
    pub(super) desktop_pointer_behavior_store: DesktopPointerBehaviorStore,

    /// AureaOS-owned tablet protocol state and ordered native event stream.
    #[cfg(feature = "drm")]
    pub(super) native_tablet_protocol: super::tablet::NativeTabletProtocol,

    /// Client-scoped tablet-v2 publication model, synchronized from native
    /// tablet lifecycle events on the Calloop thread.
    #[cfg(feature = "drm")]
    pub(super) tablet_wayland_manager:
        super::tablet_wayland::TabletWaylandManager<ClientId>,
    /// Ordered notifications awaiting delivery by the live tablet-v2 resources.
    #[cfg(feature = "drm")]
    pub(super) pending_tablet_publications:
        std::collections::VecDeque<super::tablet_wayland::TabletToolPublication<ClientId>>,
    /// Ordered, validated tablet-pad operations awaiting live Wayland resource delivery.
    #[cfg(feature = "drm")]
    pub(super) pending_tablet_pad_events:
        std::collections::VecDeque<super::tablet_wayland::TabletPadDelivery<ClientId>>,
    /// Per-client tablet-pad resource lifecycle actions awaiting Wayland delivery.
    #[cfg(feature = "drm")]
    pub(super) pending_tablet_pad_publications:
        std::collections::VecDeque<super::tablet_wayland::TabletPadPublication<ClientId>>,

    /// Provider-owned registry of live Linux input handles. Kept on the Calloop thread.
    #[cfg(feature = "drm")]
    pub(super) linux_input_devices: aurea_input_linux::LinuxInputDeviceRegistry,
    /// Last successfully applied touchpad profile for each connected device.
    #[cfg(feature = "drm")]
    pub(super) applied_touchpad_settings: AppliedTouchpadSettings,
    /// Active native backend generation for each connected Linux input device.
    #[cfg(feature = "drm")]
    pub(super) native_input_instances: HashMap<
        aurea_desktop_api::input::InputDeviceId,
        aurea_desktop_api::input::DeviceInstanceId,
    >,
    /// Last accepted native event sequence for each active device generation.
    #[cfg(feature = "drm")]
    pub(super) native_input_sequences: HashMap<
        aurea_desktop_api::input::InputDeviceId,
        aurea_desktop_api::input::InputEventSequence,
    >,
    /// Highest native connection generation observed, including retired devices.
    #[cfg(feature = "drm")]
    pub(super) native_input_generation_highwater: HashMap<
        aurea_desktop_api::input::InputDeviceId,
        u64,
    >,
    /// One guided keyboard identification flow per connected keyboard.
    #[cfg(feature = "drm")]
    pub(super) keyboard_identifications: HashMap<
        aurea_desktop_api::input::InputDeviceId,
        aurea_input::KeyboardIdentificationAssistant,
    >,
    /// Stable hardware identities for connected physical keyboards.
    #[cfg(feature = "drm")]
    pub(super) keyboard_persistent_identities:
        HashMap<aurea_desktop_api::input::InputDeviceId, String>,
    /// Independent native XKB state for each connected physical keyboard.
    #[cfg(feature = "drm")]
    pub(super) native_xkb_keyboards:
        HashMap<aurea_desktop_api::input::InputDeviceId, aurea_input_linux::XkbKeyboardState>,

    #[cfg(feature = "drm")]
    pub(super) drm_session: Option<DrmSession>,

    #[cfg(feature = "drm")]
    pub(super) drm_devices: DrmDeviceManager,

    /// In-flight multi-output display configuration, owned by the Calloop thread.
    #[cfg(feature = "drm")]
    pub(super) pending_display_configuration:
        Option<super::display_configuration::PendingDisplayConfiguration>,
    #[cfg(feature = "drm")]
    pub(super) display_configuration_receiver:
        Receiver<super::display_configuration::DisplayConfigurationRequest>,
    #[cfg(feature = "drm")]
    pub(super) display_configuration_handle:
        super::display_configuration::DisplayConfigurationHandle,

    /// Runtime DisplayId-to-OutputId mapping and public display inventory.
    #[cfg(feature = "drm")]
    pub(super) display_inventory: super::display_inventory::DisplayInventory,

    /// Current physical identity evidence indexed by transient DRM output ID.
    #[cfg(feature = "drm")]
    pub(super) drm_display_identities: DrmDisplayIdentityRegistry,

    /// Native KMS surfaces grouped by their owning DRM device.
    #[cfg(feature = "drm")]
    pub(super) drm_surfaces: HashMap<DrmNode, DrmSurfaceManager>,

    /// Active Smithay GLES presenters keyed by physical output ID.
    #[cfg(feature = "drm")]
    pub(super) smithay_outputs: SmithayOutputRegistry,

    /// GBM buffer allocation devices keyed by their DRM identity.
    #[cfg(feature = "drm")]
    pub(super) gbm_devices: GbmDeviceManager,

    /// Calloop source handles keyed by the corresponding DRM device.
    #[cfg(feature = "drm")]
    pub(super) drm_notifiers: HashMap<DrmNode, RegistrationToken>,

    #[cfg(feature = "drm")]
    pub(super) loop_handle: Option<LoopHandle<'static, WaylandState>>,

    #[cfg(feature = "drm")]
    pub(super) session_active: bool,

    /// GPU inventory and rendering preference manager.
    #[cfg(feature = "drm")]
    pub(super) gpu_manager: GpuManager,

    /// Canonical registry of discovered DRM devices.
    #[cfg(feature = "drm")]
    pub(super) drm_device_registry: DrmDeviceRegistry,

    /// Maps Udev DRM device identities to their device paths.
    #[cfg(feature = "drm")]
    pub(super) udev_device_ids: Vec<(DrmNode, PathBuf)>,

    /// Changed DRM devices waiting for output discovery.
    #[cfg(feature = "drm")]
    pub(super) udev_changed_devices: Vec<DrmNode>,

    /// Smithay GLES2/EGL renderers keyed by the DRM device that owns their GBM display.
    #[cfg(feature = "gles")]
    pub(super) gles_backends: HashMap<DrmNode, GlesBackend>,
}

#[cfg(feature = "drm")]
impl WaylandState {
    /// Transfers native tablet lifecycle changes into the client publication
    /// model. The actual Wayland send path consumes the resulting actions.
    /// Transfers native pad events into the tablet-v2 wire-operation queue.
    /// The queue is retained until live per-client pad resources are connected.
    pub(super) fn synchronize_tablet_pad_events(&mut self) {
        use super::tablet::NativeTabletPadLifecycleEvent;

        for lifecycle in self.native_tablet_protocol.drain_pad_lifecycle_events() {
            let publications = match lifecycle {
                NativeTabletPadLifecycleEvent::Added { device, topology } => self
                    .tablet_wayland_manager
                    .register_pad_for_existing_clients(device, topology),
                NativeTabletPadLifecycleEvent::Removed(device) => self
                    .tablet_wayland_manager
                    .remove_pad_for_existing_clients(device),
            };
            self.pending_tablet_pad_publications.extend(publications);
        }

        let native_events = self
            .native_tablet_protocol
            .drain_pad_events()
            .collect::<Vec<_>>();
        for event in super::tablet_wayland::translate_pad_events(native_events) {
            self.pending_tablet_pad_events.extend(
                self.tablet_wayland_manager.route_pad_event(event),
            );
        }
    }

    pub(super) fn synchronize_tablet_publications(&mut self) {
        self.synchronize_tablet_pad_events();
        use super::tablet::NativeTabletEvent;

        // Publication bookkeeping must not consume motion, axis, button,
        // proximity or pad input before the live tablet-v2 dispatcher exists.
        let events = self
            .native_tablet_protocol
            .drain_lifecycle_events()
            .collect::<Vec<_>>();

        for event in events {
            let publications = match event {
                NativeTabletEvent::ToolRegistered { id, metadata } => self
                    .tablet_wayland_manager
                    .register_tool_for_existing_clients(id, metadata),
                NativeTabletEvent::ToolRemoved { id } => self
                    .tablet_wayland_manager
                    .remove_tool_for_existing_clients(id),
                _ => continue,
            };
            self.pending_tablet_publications.extend(publications);
        }
    }
}
