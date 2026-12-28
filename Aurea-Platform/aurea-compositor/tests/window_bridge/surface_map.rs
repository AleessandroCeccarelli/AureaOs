// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_compositor::service::window_bridge::SurfaceWindowMap;
use aurea_windowing::WindowId;

fn id(n: u64) -> WindowId {
    WindowId::new(n).unwrap()
}

#[test]
fn a_surface_and_its_window_find_each_other() {
    let mut map = SurfaceWindowMap::default();
    map.insert("a", id(1));
    assert_eq!(map.window(&"a"), Some(id(1)));
    assert_eq!(map.surface(id(1)), Some(&"a"));
    assert_eq!(map.len(), 1);
}

#[test]
fn removing_a_surface_removes_both_directions() {
    let mut map = SurfaceWindowMap::default();
    map.insert("a", id(1));
    assert_eq!(map.remove(&"a"), Some(id(1)));
    assert!(map.window(&"a").is_none());
    assert!(map.surface(id(1)).is_none());
    assert!(map.is_empty());
    assert_eq!(map.remove(&"a"), None);
}
