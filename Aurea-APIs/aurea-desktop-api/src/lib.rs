// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Transitional shared contracts between AureaOS desktop components.
//!
//! This crate contains technology-independent domain contracts and a small
//! number of legacy composition interfaces awaiting consumer migration. New
//! domain APIs must not add compositor runtime handles, renderer types,
//! transport connections or Shell-owned presentation controllers here.
//! The long-term package ownership and extraction sequence are documented in
//! `docs/architecture/AURORA/03-CONTRACTS-AND-EVENTS.md` and
//! `docs/architecture/AURORA/09-SHARED-API-INVENTORY.md`.

// Allow source-included unit tests to use the same canonical crate path as
// integration tests and downstream consumers.
extern crate self as aurea_desktop_api;

pub mod accessibility;
pub mod ai;
pub mod ai_runtime;
pub mod appearance;
pub mod application;
pub mod application_menu_requests;
#[path = "backdrop.rs"]
pub mod backdrop;
pub mod calendar;
pub mod clipboard;
pub mod credential_interaction;
pub mod credentials;
pub mod desktop;
pub mod desktop_interaction;
pub mod display;
pub mod drag_drop;
pub mod emoji;
pub mod fonts;
pub mod hardware_monitor;
pub mod icons;
pub mod input;
pub mod ipc;
pub mod keyboard;
pub mod language;
pub mod menu_wire;
pub mod menus;
pub mod notes;
pub mod notifications;
pub mod power;
pub mod provider_lifecycle;
pub mod quaero;
pub mod security;
pub mod system_policy;
pub mod text_services;
pub mod tiling;
pub mod time;
pub mod window_chrome;
pub mod window_management;
#[path = "window_style.rs"]
pub mod window_style;
pub mod windows;

use std::io;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use desktop::DockPresentationController;
use desktop_interaction::DesktopInteractionSender;
use display::DisplayColorController;

/// Transitional legacy composition contract.
///
/// This signal remains only while the Shell/Desktop compositor worker is
/// migrated to the native AURORA runtime lifecycle. New services must define
/// cancellation and shutdown in their owning lifecycle contract instead.
#[doc(hidden)]
/// Shared shutdown signal used to coordinate desktop components.
#[derive(Clone, Default)]
pub struct ShutdownSignal {
    requested: Arc<AtomicBool>,
}

impl ShutdownSignal {
    /// Creates a new shutdown signal in the inactive state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Requests the component to shut down.
    pub fn request_shutdown(&self) {
        self.requested.store(true, Ordering::Release);
    }

    /// Returns whether shutdown has been requested.
    pub fn is_shutdown_requested(&self) -> bool {
        self.requested.load(Ordering::Acquire)
    }

    /// Returns a shared handle to the underlying atomic shutdown flag.
    pub fn atomic_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.requested)
    }
}

/// Transitional legacy compositor runtime interface.
///
/// This is not a reusable domain API. Keep it only for the existing Shell and
/// Desktop consumers until the native compositor runtime lifecycle migration
/// removes every dependency on this trait.
#[doc(hidden)]
/// A running compositor service.
///
/// The service is created and executed on its owning thread.
/// It does not need to be transferable between threads.
pub trait CompositorService: 'static {
    /// Returns the display endpoint identifier published after construction.
    ///
    /// The value is an owned, process-safe identifier; implementations must
    /// not expose owner-thread resources through this boundary.
    fn display_name(&self) -> Option<String> {
        None
    }

    /// Runs the compositor until shutdown is requested or an error occurs.
    fn run(&mut self, shutdown: &ShutdownSignal) -> io::Result<()>;
}

/// Transitional legacy dependency bundle for compositor startup.
///
/// Do not add new domain services or presentation controllers to this bundle.
/// Each field must move to its authoritative runtime owner as the existing
/// consumer is migrated.
#[doc(hidden)]
/// Owned dependencies transferred to the compositor during initialization.
///
/// Keeping the creation contract in one value makes additions explicit and
/// prevents the factory boundary from becoming a positional argument list.
pub struct CompositorCreateInfo {
    pub application_menus: desktop::ApplicationMenuBarController,
    pub display_color: DisplayColorController,
    pub dock_presentation: DockPresentationController,
    pub dock_windows: desktop::DockWindowsController,
    pub dock_previews: desktop::DockPreviewController,
    pub dock_system_status: desktop::DockSystemStatusController,
    pub dock_favorites: desktop::DockFavoritesController,
    pub applications: desktop::DesktopApplicationsController,
    pub interactions: DesktopInteractionSender,
    pub touchpad_settings: std::sync::mpsc::Receiver<input::TouchpadSettingsCommand>,
    pub touchpad_gesture_profiles: std::sync::mpsc::Receiver<input::TouchpadGestureProfileCommand>,
    pub pointer_settings: std::sync::mpsc::Receiver<input::PointerSettingsCommand>,
    pub pen_settings: std::sync::mpsc::Receiver<input::PenSettingsCommand>,
    pub touchscreen: std::sync::mpsc::Receiver<input::TouchscreenCommand>,
    pub desktop_pointer_behavior: std::sync::mpsc::Receiver<input::DesktopPointerBehaviorCommand>,
    pub tiling_settings: tiling::TilingSettingsController,
    pub text_insertion: text_services::TextInsertionReceiver,
    pub clipboard: std::sync::Arc<dyn clipboard::ClipboardProvider>,
    /// Trusted in-process capability for Shield protection preferences.
    pub shield_settings: Option<security::ShieldSettingsController>,
    /// Effective Shield state, published by the Shell-owned service.
    pub shield_status: Option<security::ShieldProtectionStatusController>,
}

/// Transitional legacy factory boundary retained for existing consumers.
#[doc(hidden)]
/// Creates a compositor service.
///
/// The factory can be transferred to the compositor worker thread.
/// The service itself is created inside that thread. The display controller
/// is shared with the shell and remains valid for the service lifetime.
pub trait CompositorFactory: Send + Sync + 'static {
    /// Initializes a compositor service with its shared desktop dependencies.
    fn create(&self, info: CompositorCreateInfo) -> io::Result<Box<dyn CompositorService>>;
}
