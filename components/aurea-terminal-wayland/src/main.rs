// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland window
// Copyright (C) 2026 Alessandro Ceccarelli

//! Minimal native xdg-toplevel host used to validate the presentation path.
//! Rendering is intentionally a deterministic branded first-frame surface;
//! terminal runtime attachment follows once window lifecycle is stable.

use std::{convert::TryInto, time::Duration};

use smithay_client_toolkit::reexports::{
    calloop::EventLoop,
    calloop_wayland_source::WaylandSource,
    client::{
        Connection, QueueHandle,
        globals::registry_queue_init,
        protocol::{wl_output, wl_shm, wl_surface},
    },
};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    delegate_compositor, delegate_output, delegate_registry, delegate_shm, delegate_xdg_shell,
    delegate_xdg_window,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shell::{
        WaylandSurface,
        xdg::{
            XdgShell,
            window::{Window, WindowConfigure, WindowDecorations, WindowHandler},
        },
    },
    shm::{
        Shm, ShmHandler,
        slot::{Buffer, SlotPool},
    },
};

use aurea_terminal_wayland::{
    APPLICATION_ID, DEFAULT_WINDOW_HEIGHT, DEFAULT_WINDOW_TITLE, DEFAULT_WINDOW_WIDTH,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let connection = Connection::connect_to_env()?;
    let (globals, event_queue) = registry_queue_init(&connection)?;
    let qh = event_queue.handle();

    let mut event_loop: EventLoop<TerminalWindow> = EventLoop::try_new()?;
    WaylandSource::new(connection.clone(), event_queue).insert(event_loop.handle())?;

    let compositor = CompositorState::bind(&globals, &qh)?;
    let xdg_shell = XdgShell::bind(&globals, &qh)?;
    let shm = Shm::bind(&globals, &qh)?;
    let output_state = OutputState::new(&globals, &qh);

    let surface = compositor.create_surface(&qh);
    let window = xdg_shell.create_window(surface, WindowDecorations::RequestServer, &qh);
    window.set_title(DEFAULT_WINDOW_TITLE);
    window.set_app_id(APPLICATION_ID);
    window.set_min_size(Some((560, 360)));
    window.commit();

    let initial_width = DEFAULT_WINDOW_WIDTH;
    let initial_height = DEFAULT_WINDOW_HEIGHT;
    let pool = SlotPool::new((initial_width * initial_height * 4) as usize, &shm)?;

    let mut app = TerminalWindow {
        registry_state: RegistryState::new(&globals),
        output_state,
        shm,
        pool,
        buffer: None,
        window,
        width: initial_width,
        height: initial_height,
        configured: false,
        redraw: true,
        exit: false,
    };

    while !app.exit {
        event_loop.dispatch(Duration::from_millis(50), &mut app)?;
    }
    Ok(())
}

struct TerminalWindow {
    registry_state: RegistryState,
    output_state: OutputState,
    shm: Shm,
    pool: SlotPool,
    buffer: Option<Buffer>,
    window: Window,
    width: u32,
    height: u32,
    configured: bool,
    redraw: bool,
    exit: bool,
}

impl TerminalWindow {
    fn draw(&mut self, qh: &QueueHandle<Self>) -> Result<(), Box<dyn std::error::Error>> {
        let width = self.width.max(1);
        let height = self.height.max(1);
        let stride = width.checked_mul(4).ok_or("surface stride overflow")?;
        let byte_len = (u64::from(stride) * u64::from(height)) as usize;
        if byte_len > 64 * 1024 * 1024 {
            return Err("terminal surface exceeds 64 MiB".into());
        }

        let existing = self.buffer.take();
        let (buffer, canvas) = match existing {
            Some(buffer) => match self.pool.canvas(&buffer) {
                Some(canvas) => (buffer, canvas),
                None => self.pool.create_buffer(
                    width as i32,
                    height as i32,
                    stride as i32,
                    wl_shm::Format::Argb8888,
                )?,
            },
            None => self.pool.create_buffer(
                width as i32,
                height as i32,
                stride as i32,
                wl_shm::Format::Argb8888,
            )?,
        };
        for pixel in canvas.as_chunks_mut::<4>().0 {
            let rgba: &mut [u8; 4] = pixel.try_into()?;
            *rgba = [18, 19, 21, 255];
        }

        // Branded first frame: subtle Aurea blue rule and a readable welcome
        // line. The terminal emulator output will replace this static content.
        let accent_height = 3_u32.min(height);
        for y in 0..accent_height {
            for x in 0..width {
                let offset = ((y * width + x) * 4) as usize;
                canvas[offset..offset + 4].copy_from_slice(&[0, 120, 212, 255]);
            }
        }

        self.window
            .wl_surface()
            .damage_buffer(0, 0, width as i32, height as i32);
        // SCTK 0.20 uses the surface itself as frame-callback user data.
        self.window
            .wl_surface()
            .frame(qh, self.window.wl_surface().clone());
        buffer.attach_to(self.window.wl_surface())?;
        self.buffer = Some(buffer);
        self.window.commit();
        self.redraw = false;
        Ok(())
    }
}

impl CompositorHandler for TerminalWindow {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: i32,
    ) {
        self.redraw = true;
    }

    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
        self.redraw = true;
    }

    fn frame(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {
        if self.redraw && self.draw(qh).is_err() {
            self.exit = true;
        }
    }

    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for TerminalWindow {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }

    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl WindowHandler for TerminalWindow {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window) {
        self.exit = true;
    }

    fn configure(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        _: &Window,
        configure: WindowConfigure,
        _: u32,
    ) {
        self.width = configure
            .new_size
            .0
            .map(|v| v.get())
            .unwrap_or(DEFAULT_WINDOW_WIDTH)
            .max(560);
        self.height = configure
            .new_size
            .1
            .map(|v| v.get())
            .unwrap_or(DEFAULT_WINDOW_HEIGHT)
            .max(360);
        self.configured = true;
        self.redraw = true;
        if self.draw(qh).is_err() {
            self.exit = true;
        }
    }
}

impl ShmHandler for TerminalWindow {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

delegate_compositor!(TerminalWindow);
delegate_output!(TerminalWindow);
delegate_shm!(TerminalWindow);
delegate_xdg_shell!(TerminalWindow);
delegate_xdg_window!(TerminalWindow);
delegate_registry!(TerminalWindow);

impl ProvidesRegistryState for TerminalWindow {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState,];
}
