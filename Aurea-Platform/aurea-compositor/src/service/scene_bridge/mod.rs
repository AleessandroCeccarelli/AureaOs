// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Translate authoritative Wayland and Windowing snapshots into scene nodes.
//!
//! This bridge does not change window policy or retain surface buffers.

mod producer;

pub(super) use producer::SceneProducer;
