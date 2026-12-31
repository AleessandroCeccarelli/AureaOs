// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Renderer-neutral desktop scene description.
//!
//! A scene records which committed Wayland surfaces should be presented and
//! where they belong. It deliberately owns no Wayland buffer lease, imported
//! image, GPU object, output state or presentation lifecycle.

mod bounds;
mod builder;
mod error;
mod frame;
mod layer;
mod manager;
mod node;
mod opacity;

pub use bounds::SceneRect;
pub use builder::{MAX_SCENE_NODES, SceneBuilder};
pub use error::SceneError;
pub use frame::SceneSnapshot;
pub use layer::SceneLayer;
pub use manager::SceneManager;
pub use node::SceneNode;
pub use opacity::SceneOpacity;
