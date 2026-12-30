// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! What the client said about its window, and the policy constants.

/// How far each window of an application is offset from the previous one, in
/// logical pixels, down and to the right.
pub const CASCADE_STEP: i32 = 30;

/// The share of the work area, in percent, a window takes when the client
/// asks for no size.
pub const DEFAULT_SIZE_PERCENT: u32 = 60;

/// The largest default size, in logical pixels, whatever the work area: on a
/// large display a window that asked for nothing stays a comfortable size.
pub const DEFAULT_MAX_SIZE: (u32, u32) = (1280, 800);

/// What placement needs to know about a window that became visible.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacementRequest<S> {
    pub app_id: Option<String>,
    /// The window this one is a dialog of.
    pub parent: Option<S>,
    pub size: Option<(u32, u32)>,
    pub minimum_size: Option<(u32, u32)>,
    pub maximum_size: Option<(u32, u32)>,
}

impl<S> Default for PlacementRequest<S> {
    fn default() -> Self {
        Self {
            app_id: None,
            parent: None,
            size: None,
            minimum_size: None,
            maximum_size: None,
        }
    }
}
