// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! What a client says about its toplevel reaches the compositor when the
//! window becomes visible.

use std::os::fd::AsFd;

use aurea_wayland::{ToplevelMapInfo, WaylandSurfaceId, XdgToplevelEvent};
use wayland_client::protocol::{
    wl_shm::{Format, WlShm},
    wl_surface::WlSurface,
};
use wayland_protocols::xdg::shell::client::{
    xdg_surface::XdgSurface, xdg_toplevel::XdgToplevel, xdg_wm_base::XdgWmBase,
};

use crate::harness::Harness;

struct Window {
    surface: WlSurface,
    id: WaylandSurfaceId,
    xdg: XdgSurface,
    toplevel: XdgToplevel,
}

fn open_toplevel(harness: &mut Harness, base: &XdgWmBase) -> Window {
    let (surface, id) = harness.surface();
    let xdg = base.get_xdg_surface(&surface, &harness.qh, ());
    let toplevel = xdg.get_toplevel(&harness.qh, ());
    Window {
        surface,
        id,
        xdg,
        toplevel,
    }
}

/// Performs the initial commit, acknowledges the configure and commits a
/// buffer, which maps the window.
fn map(harness: &mut Harness, window: &Window) {
    let shm: WlShm = harness.bind(1);
    window.surface.commit();
    harness.pump();
    let serial = *harness
        .client
        .xdg_configures
        .last()
        .expect("the server configures the window after its first commit");
    window.xdg.ack_configure(serial);

    let file = tempfile_with(64 * 64 * 4);
    let pool = shm.create_pool(file.as_fd(), 64 * 64 * 4, &harness.qh, ());
    let buffer = pool.create_buffer(0, 64, 64, 64 * 4, Format::Argb8888, &harness.qh, ());
    window.surface.attach(Some(&buffer), 0, 0);
    window.surface.commit();
    harness.pump();
}

fn tempfile_with(size: u64) -> std::fs::File {
    let path = std::env::temp_dir().join(format!("aurea-toplevel-test-{}", std::process::id()));
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)
        .unwrap();
    std::fs::remove_file(&path).unwrap();
    file.set_len(size).unwrap();
    file
}

fn mapped(harness: &mut Harness) -> Vec<(WaylandSurfaceId, ToplevelMapInfo)> {
    harness
        .state
        .take_toplevel_events()
        .into_iter()
        .filter_map(|event| match event {
            XdgToplevelEvent::Mapped { surface, info } => Some((surface, info)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_map_event_carries_app_id_and_the_size_the_client_set() {
    let mut harness = Harness::new();
    let base: XdgWmBase = harness.bind(5);
    let window = open_toplevel(&mut harness, &base);
    window.toplevel.set_app_id("org.aurea.terminal".to_owned());
    window.toplevel.set_min_size(200, 100);
    window.toplevel.set_max_size(0, 900);
    window.xdg.set_window_geometry(0, 0, 640, 480);
    map(&mut harness, &window);

    let events = mapped(&mut harness);
    assert_eq!(events.len(), 1);
    let (surface, info) = &events[0];
    assert_eq!(surface, &window.id);
    assert_eq!(info.app_id.as_deref(), Some("org.aurea.terminal"));
    assert_eq!(info.size, Some((640, 480)));
    assert_eq!(info.minimum_size, Some((200, 100)));
    assert_eq!(info.maximum_size, Some((0, 900)));
    assert_eq!(info.parent, None);
}

#[test]
fn a_window_that_sets_no_geometry_reports_the_size_of_its_buffer() {
    let mut harness = Harness::new();
    let base: XdgWmBase = harness.bind(5);
    let window = open_toplevel(&mut harness, &base);
    map(&mut harness, &window);

    let events = mapped(&mut harness);
    assert_eq!(events.len(), 1);
    assert_eq!(
        events[0].1,
        ToplevelMapInfo {
            size: Some((64, 64)),
            ..ToplevelMapInfo::default()
        }
    );
}

#[test]
fn a_dialog_names_its_parent() {
    let mut harness = Harness::new();
    let base: XdgWmBase = harness.bind(5);
    let parent = open_toplevel(&mut harness, &base);
    let dialog = open_toplevel(&mut harness, &base);
    dialog.toplevel.set_parent(Some(&parent.toplevel));
    map(&mut harness, &dialog);

    let events = mapped(&mut harness);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].1.parent.as_ref(), Some(&parent.id));
}

#[test]
fn a_window_cannot_be_its_own_parent() {
    let mut harness = Harness::new();
    let base: XdgWmBase = harness.bind(5);
    let window = open_toplevel(&mut harness, &base);
    window.toplevel.set_parent(Some(&window.toplevel));
    let error = harness.pump_expecting_error();
    assert!(error.is_some(), "the server must refuse a self-parent");
}

#[test]
fn removing_the_parent_clears_it() {
    let mut harness = Harness::new();
    let base: XdgWmBase = harness.bind(5);
    let parent = open_toplevel(&mut harness, &base);
    let dialog = open_toplevel(&mut harness, &base);
    dialog.toplevel.set_parent(Some(&parent.toplevel));
    dialog.toplevel.set_parent(None);
    map(&mut harness, &dialog);

    let events = mapped(&mut harness);
    assert_eq!(events[0].1.parent, None);
}
