// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal font backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded discovery of installed fonts, classified without loading shaping data.

use std::path::{Path, PathBuf};

use skrifa::MetadataProvider;
use skrifa::attribute::Style;
use skrifa::instance::{LocationRef, Size};
use skrifa::raw::FileRef;
use skrifa::string::StringId;

use super::face::MAX_FONT_FILE_BYTES;

const MAX_SCAN_DEPTH: usize = 8;
const MAX_SCANNED_FILES: usize = 8192;

/// Metadata of one installed face, enough to choose it without shaping.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct FontCandidate {
    pub path: PathBuf,
    pub index: u32,
    pub family: String,
    pub bold: bool,
    pub italic: bool,
    pub monospace: bool,
}

pub(super) fn default_font_directories() -> Vec<PathBuf> {
    let mut directories = vec![
        PathBuf::from("/usr/share/fonts"),
        PathBuf::from("/usr/local/share/fonts"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        directories.push(home.join(".local/share/fonts"));
        directories.push(home.join(".fonts"));
    }
    directories
}

pub(super) fn discover(directories: &[PathBuf]) -> Vec<FontCandidate> {
    let mut files = Vec::new();
    for directory in directories {
        collect_files(directory, 0, &mut files);
    }
    let mut candidates = Vec::new();
    for path in files {
        classify_file(&path, &mut candidates);
    }
    candidates.sort_by(|a, b| (&a.family, &a.path, a.index).cmp(&(&b.family, &b.path, b.index)));
    candidates
}

fn collect_files(directory: &Path, depth: usize, files: &mut Vec<PathBuf>) {
    if depth > MAX_SCAN_DEPTH || files.len() >= MAX_SCANNED_FILES {
        return;
    }
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        if files.len() >= MAX_SCANNED_FILES {
            return;
        }
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            collect_files(&path, depth + 1, files);
        } else if file_type.is_file() && has_font_extension(&path) {
            files.push(path);
        }
    }
}

fn has_font_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            ["ttf", "otf", "ttc", "otc"]
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        })
}

fn classify_file(path: &Path, candidates: &mut Vec<FontCandidate>) {
    let Ok(metadata) = std::fs::metadata(path) else {
        return;
    };
    if metadata.len() > MAX_FONT_FILE_BYTES {
        return;
    }
    let Ok(data) = std::fs::read(path) else {
        return;
    };
    let Ok(file) = FileRef::new(&data) else {
        return;
    };
    let faces: Vec<_> = match file {
        FileRef::Font(font) => vec![(0u32, font)],
        FileRef::Collection(collection) => (0..collection.len())
            .filter_map(|index| collection.get(index).ok().map(|font| (index, font)))
            .collect(),
    };
    for (index, font) in faces {
        let Some(family) = font
            .localized_strings(StringId::TYPOGRAPHIC_FAMILY_NAME)
            .english_or_first()
            .or_else(|| {
                font.localized_strings(StringId::FAMILY_NAME)
                    .english_or_first()
            })
            .map(|name| name.chars().collect::<String>())
        else {
            continue;
        };
        let attributes = font.attributes();
        candidates.push(FontCandidate {
            path: path.to_path_buf(),
            index,
            family,
            bold: attributes.weight.value() >= 600.0,
            italic: attributes.style != Style::Normal,
            monospace: font
                .metrics(Size::unscaled(), LocationRef::default())
                .is_monospace,
        });
    }
}
