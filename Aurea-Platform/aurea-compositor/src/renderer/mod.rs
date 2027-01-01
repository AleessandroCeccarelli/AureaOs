// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! CPU reference composition of leased shared-memory surface snapshots.

mod error;
mod frame;
mod manager;
mod rasterizer;
mod surface;
mod target;

pub use error::SoftwareRenderError;
pub use frame::{RenderedFrame, RenderedPixelFormat};
pub use manager::SoftwareRendererManager;
pub use surface::SoftwareSurface;
pub use target::RenderTarget;
