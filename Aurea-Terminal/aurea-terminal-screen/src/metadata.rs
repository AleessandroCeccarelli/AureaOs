// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Safe, bounded metadata parsed from terminal OSC sequences.

const MAX_TITLE_CHARS: usize = 256;
const MAX_CWD_BYTES: usize = 4096;
const MAX_HYPERLINK_BYTES: usize = 2048;

/// OSC 8 hyperlink metadata. The UI must not automatically open this URI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hyperlink {
    pub id: Option<String>,
    /// Shared so every cell printed under this link can carry it cheaply.
    pub uri: std::sync::Arc<str>,
}

/// Window and shell metadata advertised by the running terminal application.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TerminalMetadata {
    title: Option<String>,
    icon_name: Option<String>,
    working_directory: Option<String>,
    active_hyperlink: Option<Hyperlink>,
}

impl TerminalMetadata {
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }
    pub fn icon_name(&self) -> Option<&str> {
        self.icon_name.as_deref()
    }
    pub fn working_directory(&self) -> Option<&str> {
        self.working_directory.as_deref()
    }
    pub fn active_hyperlink(&self) -> Option<&Hyperlink> {
        self.active_hyperlink.as_ref()
    }

    pub(crate) fn apply_osc(&mut self, params: &[Vec<u8>]) {
        let Some(command) = params
            .first()
            .and_then(|value| std::str::from_utf8(value).ok())
        else {
            return;
        };
        match command {
            "0" => {
                if let Some(value) = params.get(1) {
                    let title = sanitize(value, MAX_TITLE_CHARS);
                    self.title = Some(title.clone());
                    self.icon_name = Some(title);
                }
            }
            "1" => {
                if let Some(value) = params.get(1) {
                    self.icon_name = Some(sanitize(value, MAX_TITLE_CHARS));
                }
            }
            "2" => {
                if let Some(value) = params.get(1) {
                    self.title = Some(sanitize(value, MAX_TITLE_CHARS));
                }
            }
            "7" => {
                if let Some(value) = params.get(1) {
                    let cwd = sanitize(value, MAX_CWD_BYTES);
                    if cwd.starts_with("file://") {
                        self.working_directory = Some(cwd);
                    }
                }
            }
            "8" => self.set_hyperlink(params),
            // OSC 52 clipboard access is intentionally not implemented here.
            // Clipboard writes require a separate user-consent policy.
            _ => {}
        }
    }

    fn set_hyperlink(&mut self, params: &[Vec<u8>]) {
        let uri = params
            .get(2)
            .map(|value| sanitize(value, MAX_HYPERLINK_BYTES))
            .unwrap_or_default();
        if uri.is_empty() {
            self.active_hyperlink = None;
            return;
        }
        let allowed = ["https://", "http://", "mailto:", "file://"];
        if !allowed.iter().any(|prefix| uri.starts_with(prefix)) {
            self.active_hyperlink = None;
            return;
        }
        let id = params
            .get(1)
            .and_then(|value| std::str::from_utf8(value).ok())
            .and_then(|value| value.strip_prefix("id="))
            .map(|value| sanitize(value.as_bytes(), 128));
        self.active_hyperlink = Some(Hyperlink {
            id,
            uri: uri.into(),
        });
    }
}

fn sanitize(bytes: &[u8], maximum: usize) -> String {
    String::from_utf8_lossy(bytes)
        .chars()
        .filter(|character| !character.is_control())
        .take(maximum)
        .collect()
}
