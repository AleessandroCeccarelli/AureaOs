// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Renderer-local backdrop resources. All objects stay on the GLES owner thread.

mod capture;
mod manager;
mod target;
pub mod shaders;
pub mod programs;

pub use manager::GlesBackdropManager;
pub use target::GlesBackdropTargetError;
