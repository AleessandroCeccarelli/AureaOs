// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native Wayland host: connects the display server to TerminalView.
//! Clipboard uses only the standard Wayland data-device protocol.

mod activation;
mod clipboard;
mod connection;
mod cursor_shape;
mod fractional_scale;
mod globals;
mod key_repeat;
mod keyboard;
mod keymap;
mod new_window;
mod output;
mod pointer;
mod preferences_store;
mod scale;
mod scroll;
mod seat;
mod shm;
mod state;
mod surface;
mod window;
mod window_state;

use std::time::Duration;

use calloop::{
    EventLoop,
    timer::{TimeoutAction, Timer},
};
use wayland_client::{Connection, globals::registry_queue_init};

use crate::view::TerminalView;
use crate::{DEFAULT_WINDOW_HEIGHT, DEFAULT_WINDOW_WIDTH};

use state::TerminalWindow;

/// Interval between PTY drains; frames are still paced by the compositor.
const POLL_INTERVAL: Duration = Duration::from_millis(8);

/// Start Terminal as a regular Wayland client.
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let connection = Connection::connect_to_env()?;
    let (globals, event_queue) = registry_queue_init::<TerminalWindow>(&connection)?;
    let qh = event_queue.handle();

    let mut event_loop: EventLoop<TerminalWindow> = EventLoop::try_new()?;

    // Preferences saved by the user come back on the next start; a missing or
    // damaged file means the canonical defaults.
    let store = preferences_store::PreferencesStore::for_current_user();
    let saved = store.as_ref().map(|store| store.load()).unwrap_or_default();
    let mut view =
        TerminalView::with_preferences(DEFAULT_WINDOW_WIDTH, DEFAULT_WINDOW_HEIGHT, saved)?;
    // The window follows the system Light/Dark choice published through the
    // standard XDG Settings portal; without it the window stays light.
    view.set_appearance_provider(std::sync::Arc::new(
        aurea_appearance_client::PortalAppearanceProvider::session(),
    ));
    // Long-running command notices go to the system service over the standard
    // session-bus interface; without a service they are silently dropped.
    let notifications = std::sync::Arc::new(
        aurea_notification_client::FreedesktopNotificationProvider::session("Aurea Terminal"),
    );
    // Clicks on those notices come back on the same bus and focus the tab.
    if let Some(events) = notifications.events() {
        view.set_notification_events(events);
    }
    view.set_notification_provider(notifications);
    let mut app = TerminalWindow::new(&globals, &qh, event_loop.handle(), view)?;
    let mut pump = connection::ConnectionPump::new(connection.clone(), event_queue);
    pump.watch(&event_loop.handle())?;
    pump.dispatch_pending(&mut app)?;

    let tick_connection = connection.clone();
    event_loop
        .handle()
        .insert_source(Timer::from_duration(POLL_INTERVAL), move |_, _, app| {
            app.tick(&tick_connection);
            if let Some(preferences) = app.view.take_preference_change()
                && let Some(store) = &store
                && let Err(error) = store.save(&preferences)
            {
                eprintln!("Aurea Terminal: preferences not saved: {error}");
            }
            TimeoutAction::ToDuration(POLL_INTERVAL)
        })
        .map_err(|error| format!("timer: {error}"))?;

    while !app.exit {
        event_loop.dispatch(Duration::from_millis(50), &mut app)?;
        pump.pump(&mut app)?;
    }
    Ok(())
}
