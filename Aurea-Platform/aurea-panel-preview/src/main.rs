// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

//! `aurea-panel-preview <output-directory>` writes PNG previews of the shell panels.

use std::{path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    let Some(directory) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("usage: aurea-panel-preview <output-directory>");
        return ExitCode::from(2);
    };
    match aurea_panel_preview::scenes::render_all(&directory) {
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
