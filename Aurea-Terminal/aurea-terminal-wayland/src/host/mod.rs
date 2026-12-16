// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native Wayland host: connects the display server to `TerminalView`.
//!
//! One responsibility per file: `state` (the window state), `window`
//! (surface, configure, drawing), `seat` (device discovery), `keyboard`,
//! `pointer` and `output` (protocol handlers). All behavior lives in the
//! display-independent view controller.

mod keyboard;
mod output;
mod pointer;
mod seat;
mod state;
mod window;

use std::{sync::Arc, time::Duration};

use aurea_desktop_api::application::ApplicationContext;
use smithay_client_toolkit::reexports::{
    calloop::{
        EventLoop,
        timer::{TimeoutAction, Timer},
    },
    calloop_wayland_source::WaylandSource,
    client::{Connection, globals::registry_queue_init},
};

use aurea_terminal_wayland::view::TerminalView;
use aurea_terminal_wayland::{DEFAULT_WINDOW_HEIGHT, DEFAULT_WINDOW_WIDTH};

use state::TerminalWindow;

/// Interval between PTY drains; frames are still paced by the compositor.
const POLL_INTERVAL: Duration = Duration::from_millis(8);

/// Standalone entry point. System launchers should call `run_with_context`
/// and pass the capability set created for this application instance.
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    run_with_context(ApplicationContext::default())
}

/// Run Terminal with the capabilities granted by AureaOS to this application.
pub fn run_with_context(
    context: ApplicationContext,
) -> Result<(), Box<dyn std::error::Error>> {
    let connection = Connection::connect_to_env()?;
    let (globals, event_queue) = registry_queue_init(&connection)?;
    let qh = event_queue.handle();

    let mut event_loop: EventLoop<TerminalWindow> = EventLoop::try_new()?;
    WaylandSource::new(connection.clone(), event_queue).insert(event_loop.handle())?;

    let view = TerminalView::new_with_context(
        DEFAULT_WINDOW_WIDTH,
        DEFAULT_WINDOW_HEIGHT,
        &context,
    )?;
    let mut app = TerminalWindow::new(&globals, &qh, event_loop.handle(), view)?;

    event_loop
        .handle()
        .insert_source(Timer::from_duration(POLL_INTERVAL), |_, _, app| {
            app.tick();
            TimeoutAction::ToDuration(POLL_INTERVAL)
        })
        .map_err(|error| format!("timer: {error}"))?;

    while !app.exit {
        event_loop.dispatch(Duration::from_millis(50), &mut app)?;
    }
    Ok(())
}
