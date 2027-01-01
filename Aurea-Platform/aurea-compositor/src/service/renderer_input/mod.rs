// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owner-thread handoff of exact committed surfaces to renderer consumers.

mod error;
mod frame;
mod manager;
mod shm_read;

pub use error::RendererInputError;
pub use frame::RendererSurfaceFrame;
pub use manager::RendererInputManager;
pub use shm_read::RendererSurfaceReadError;
