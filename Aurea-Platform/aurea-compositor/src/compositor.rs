// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Core Wayland compositor state and module coordination.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::{Arc, Mutex, mpsc::Receiver},
    time::Instant,
};

use aurea_desktop_api::clipboard::ClipboardSelectionEvent;
use aurea_input::TouchContactManager;
use aurea_desktop_api::{
    desktop::{
        DesktopManager as DesktopItemsManager, DockPresentationController, DockWindowsController,
    },
    desktop_interaction::DesktopInteractionSender,
    input::InputDeviceProvider,
};

use smithay::{
    backend::input::Keycode,
    input::{
        Seat, SeatHandler, SeatState,
        pointer::{CursorImageStatus, Focus},
        touch::TouchHandle,
    },
    output::Output,
    reexports::wayland_server::{
        DisplayHandle, Resource,
        backend::ClientId,
        protocol::{wl_callback::WlCallback, wl_shm::Format, wl_surface::WlSurface},
    },
    utils::IsAlive,
    wayland::{
        compositor::{CompositorState, SurfaceAttributes, with_states},
        input_method::{InputMethodHandler, InputMethodManagerState, PopupSurface},
        shell::xdg::XdgShellState,
        shm::ShmState,
        tablet_manager::{TabletManagerState, TabletSeatHandler},
        text_input::TextInputManagerState,
    },
};

#[cfg(feature = "drm")]
use smithay::wayland::dmabuf::{DmabufFeedback, DmabufGlobal, DmabufState};

use crate::{
    desktop::{DesktopManager, WallpaperRuntime},
    frame::FrameScheduler,
    input::{
        coordinator::InteractionCoordinator,
        cursor_animation::CursorLocateAnimation,
        cursor_trail::CursorTrail,
        interaction::{GestureProfile, InteractionEngine},
        pointer_settings::PointerSettings,
        pointing::{
            AbsolutePointerOutputMap, PointerManager, PointingDeviceService, TabletCalibrationMap,
            TabletOutputMap, TabletProfileStore, TabletToolRegistry,
            TouchscreenCalibration, TouchscreenCalibrationError, TouchscreenCalibrationMap,
            TouchscreenCalibrationSessions, TouchscreenCalibrationStore, TouchscreenOutputMap,
            TouchscreenOutputStore, TouchscreenSlotMap, WindowManagementPreferencesStore,
        },
    },
    output::{OutputId, manager::OutputManager},
    window_manager::WindowManager,
};

#[cfg(feature = "drm")]
use crate::server::TabletWaylandManager;

mod seat_handlers;
mod keyboard_settings;
mod construction;
mod display_runtime_state;
mod state;
mod session_services;
pub(crate) use session_services::CompositorSessionServices;
mod clipboard_flyout_input;
mod clipboard_selection;
mod clipboard_flyout_keys;
mod cursor;
mod desktop_activation;
mod desktop_click_tracker;
mod desktop_selection;
mod desktop_services;
mod dock;
mod fractional_scale;
mod frame_scheduling;
mod hardware_keys_input;
pub(crate) mod input_coordination;
mod interaction;
pub(crate) mod keyboard;
mod keyboard_compose;
mod keyboard_geometry_store;
mod keyboard_num_lock_store;
mod keyboard_runtime;
mod keyboard_settings_state;
mod keyboard_shortcut_state;
mod keyboard_shortcuts;
mod notification_center_input;
mod notification_toasts_input;
mod output_configuration;
mod output_membership;
mod output_publication;
mod output_reconciliation;
mod pointer;
mod pointer_axis;
mod pointer_bounds;
pub(crate) mod pointer_button;
#[cfg(feature = "drm")]
mod pointer_gestures;
mod pointer_placement;
mod pointer_location;
mod pointer_position;
mod pointing_runtime_state;
mod pointer_settings;
mod pointing_devices;
pub(crate) mod popup_placement;
mod protocol_resources;
mod rendering;
mod settings_text_input;
mod snap_assist;
mod surface_output_reconciliation;
mod surface_output_tracking;
#[cfg(feature = "drm")]
mod tablet;
mod tablet_calibration;
mod tablet_output_mapping;
mod text_focus;
#[cfg(feature = "drm")]
mod tablet_publication;
pub(crate) mod tiling;
mod touchscreen;
mod touchscreen_calibration;
mod touchscreen_management;
mod window_move_grab;
pub(crate) mod window_placement;
mod windows;
mod workspace;
mod windowing_runtime_state;
mod window_protocol_registry;
mod windowing_lifecycle;
mod workspace_transitions;

use desktop_click_tracker::DesktopClickTracker;
use surface_output_tracking::SurfaceOutputTracker;

pub use frame_scheduling::CompositorFrameError;
pub use output_configuration::CompositorOutputConfigurationError;
pub use output_reconciliation::OutputReconciliationError;
pub use rendering::CompositorRenderError;

pub use state::AureaCompositor;

#[cfg(test)]
#[path = "../tests/unit/shm_protocol.rs"]
mod shm_protocol_tests;
