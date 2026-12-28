// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! The surface to window mapping.

use std::{collections::HashMap, hash::Hash};

use aurea_windowing::WindowId;

/// Each surface has at most one window and each window one surface.
#[derive(Debug)]
pub struct SurfaceWindowMap<S> {
    windows: HashMap<S, WindowId>,
    surfaces: HashMap<WindowId, S>,
}

impl<S> Default for SurfaceWindowMap<S> {
    fn default() -> Self {
        Self {
            windows: HashMap::new(),
            surfaces: HashMap::new(),
        }
    }
}

impl<S: Clone + Eq + Hash> SurfaceWindowMap<S> {
    pub fn insert(&mut self, surface: S, window: WindowId) {
        self.surfaces.insert(window, surface.clone());
        self.windows.insert(surface, window);
    }

    pub fn window(&self, surface: &S) -> Option<WindowId> {
        self.windows.get(surface).copied()
    }

    pub fn surface(&self, window: WindowId) -> Option<&S> {
        self.surfaces.get(&window)
    }

    pub fn remove(&mut self, surface: &S) -> Option<WindowId> {
        let window = self.windows.remove(surface)?;
        self.surfaces.remove(&window);
        Some(window)
    }

    pub fn len(&self) -> usize {
        self.windows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.windows.is_empty()
    }
}
