// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! GLES shaders are consumed as runtime assets; no SPIR-V/Vulkan build step is required.

fn main() {
    println!("cargo:rerun-if-changed=shaders");
}
