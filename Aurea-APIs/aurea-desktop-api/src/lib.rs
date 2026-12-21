// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared contracts between AureaOS desktop components.
//!
//! This crate contains technology-independent interfaces.
//! It must not depend on the shell, compositor or graphics backends.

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
pub mod emoji;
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
pub mod quaero;
pub mod security;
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

/// A running compositor service.
///
/// The service is created and executed on its owning thread.
/// It does not need to be transferable between threads.
pub trait CompositorService: 'static {
    /// Transfers a one-shot private connection for the Shell-owned input method.
    ///
    /// Implementations that do not provide a native trusted input method may
    /// return None. The stream is a capability and must not be published to
    /// ordinary application clients.
    fn take_trusted_input_method_connection(&mut self) -> Option<std::os::unix::net::UnixStream> {
        None
    }

    /// Runs the compositor until shutdown is requested or an error occurs.
    fn run(&mut self, shutdown: &ShutdownSignal) -> io::Result<()>;
}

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
}

/// Creates a compositor service.
///
/// The factory can be transferred to the compositor worker thread.
/// The service itself is created inside that thread. The display controller
/// is shared with the shell and remains valid for the service lifetime.
pub trait CompositorFactory: Send + Sync + 'static {
    /// Initializes a compositor service with its shared desktop dependencies.
    fn create(&self, info: CompositorCreateInfo) -> io::Result<Box<dyn CompositorService>>;
}
