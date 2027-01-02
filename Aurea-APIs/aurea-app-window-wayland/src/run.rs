// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window (Wayland)
// Copyright (C) 2026 Alessandro Ceccarelli

use std::time::Duration;

use aurea_app_window::{App, Context};
use calloop::{
    EventLoop,
    timer::{TimeoutAction, Timer},
};
use wayland_client::{Connection, globals::registry_queue_init};

use crate::{connection::ConnectionPump, error::RunError, host::Host};

/// How long one loop turn may wait for the compositor.
const WAIT: Duration = Duration::from_millis(50);

/// Opens the window of `app` and runs it until it is closed.
pub fn run<A: App + 'static>(app: A) -> Result<(), RunError> {
    let tick = app.config().tick;
    let connection =
        Connection::connect_to_env().map_err(|error| RunError::new("connect", error))?;
    let (globals, queue) = registry_queue_init::<Host<A>>(&connection)
        .map_err(|error| RunError::new("registry", error))?;
    let qh = queue.handle();
    let mut event_loop: EventLoop<Host<A>> =
        EventLoop::try_new().map_err(|error| RunError::new("event loop", error))?;

    let mut host = Host::new(connection.clone(), &globals, &qh, event_loop.handle(), app)?;
    let mut pump = ConnectionPump::new(connection, queue);
    pump.watch(&event_loop.handle())?;
    pump.dispatch_pending(&mut host)?;
    host.process_drops();

    if let Some(interval) = tick {
        event_loop
            .handle()
            .insert_source(Timer::from_duration(interval), move |_, _, host| {
                let mut context = Context::new();
                host.app.tick(&mut context);
                host.apply(context.take());
                host.redraw_if_needed();
                TimeoutAction::ToDuration(interval)
            })
            .map_err(|error| RunError::new("timer", error))?;
    }

    while !host.exit {
        event_loop
            .dispatch(WAIT, &mut host)
            .map_err(|error| RunError::new("event loop", error))?;
        pump.pump(&mut host)?;
        host.process_drops();
    }
    Ok(())
}
