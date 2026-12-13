// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Renderer-local backdrop resources. All objects stay on the GLES owner thread.

mod capture;
mod manager;
pub mod material;
mod target;
pub mod shaders;
pub mod programs;

pub use manager::GlesBackdropManager;
pub use material::{BackdropMaterial, BackdropMaterialKind};
pub use target::GlesBackdropTargetError;
