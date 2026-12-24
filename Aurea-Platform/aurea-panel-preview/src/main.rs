// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

//! `aurea-panel-preview <output-directory>` writes PNG previews of the shell panels.

use std::{path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    let Some(directory) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("usage: aurea-panel-preview <output-directory> [raster-scale]");
        return ExitCode::from(2);
    };
    let raster = match std::env::args().nth(2) {
        Some(value) => match value.parse::<usize>() {
            Ok(scale) if (1..=8).contains(&scale) => scale,
            _ => {
                eprintln!("aurea-panel-preview: raster scale must be 1..=8");
                return ExitCode::from(2);
            }
        },
        None => aurea_panel_preview::scenes::DEFAULT_RASTER,
    };
    match aurea_panel_preview::scenes::render_all(&directory, raster) {
        Ok(files) => {
            for file in files {
                println!("{}", directory.join(file).display());
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("aurea-panel-preview: {error}");
            ExitCode::FAILURE
        }
    }
}
