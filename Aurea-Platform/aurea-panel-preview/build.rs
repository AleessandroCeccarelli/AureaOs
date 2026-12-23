// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

//! Makes the compositor's own text rasterizer (`render/text.rs` and its
//! children) available to this tool without copying it into the repository.
//!
//! Rust treats a file loaded through `#[path]` as a directory module, so the
//! children of `text.rs` would be searched next to it. The build script lays
//! the same sources out as `text/mod.rs` plus siblings inside `OUT_DIR`; the
//! compositor files stay the single source of truth.

use std::{env, fs, path::PathBuf};

const CHILDREN: [&str; 4] = ["animation_schedule", "color_emoji", "emoji", "font_set"];

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let render = manifest.join("../aurea-compositor/src/render");
    let out = PathBuf::from(env::var("OUT_DIR").expect("out dir")).join("text");
    fs::create_dir_all(&out).expect("create text output directory");

    let entry = render.join("text.rs");
    println!("cargo:rerun-if-changed={}", entry.display());
    copy_without_compositor_tests(&entry, &out.join("mod.rs"));
    for child in CHILDREN {
        let source = render.join("text").join(format!("{child}.rs"));
        println!("cargo:rerun-if-changed={}", source.display());
        copy_without_compositor_tests(&source, &out.join(format!("{child}.rs")));
    }

    let module = format!(
        "#[path = {:?}]\npub mod text;\n",
        out.join("mod.rs").display().to_string()
    );
    fs::write(
        PathBuf::from(env::var("OUT_DIR").unwrap()).join("text_module.rs"),
        module,
    )
    .expect("write text module declaration");
}

/// Copies a compositor source file, dropping its `#[cfg(test)] #[path = ".../tests/unit/..."] mod tests;`
/// trailer: those tests live in the compositor crate and run there.
fn copy_without_compositor_tests(source: &PathBuf, destination: &PathBuf) {
    let text = fs::read_to_string(source).expect("read compositor source");
    let lines: Vec<&str> = text.lines().collect();
    let mut kept = Vec::with_capacity(lines.len());
    let mut index = 0;
    while index < lines.len() {
        let is_test_trailer = lines[index].trim() == "#[cfg(test)]"
            && lines
                .get(index + 1)
                .is_some_and(|line| line.contains("tests/unit/"))
            && lines
                .get(index + 2)
                .is_some_and(|line| line.trim() == "mod tests;");
        if is_test_trailer {
            index += 3;
        } else {
            kept.push(lines[index]);
            index += 1;
        }
    }
    fs::write(destination, kept.join("\n") + "\n").expect("write compositor source copy");
}
