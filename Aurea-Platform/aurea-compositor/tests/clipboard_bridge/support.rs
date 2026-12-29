// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! A selection port without a Wayland connection, and a service to record in.

use std::{
    collections::HashMap,
    io::{self, Write},
    os::unix::net::UnixStream,
    sync::Arc,
    time::{Duration, Instant},
};

use aurea_clipboard::{ClipboardHistoryEngine, ClipboardService, VolatileClipboardHistoryStore};
use aurea_compositor::service::clipboard_bridge::{SelectionChange, SelectionPort};
use aurea_desktop_api::clipboard::{ClipboardHistoryPolicy, ClipboardHistoryQuery};

#[derive(Default)]
pub struct FakePort {
    pub change: Option<SelectionChange>,
    pub data: HashMap<String, Vec<u8>>,
    pub reads: Vec<String>,
}

impl FakePort {
    pub fn offering(data: &[(&str, &[u8])]) -> Self {
        let mut port = Self {
            data: data
                .iter()
                .map(|(mime, bytes)| ((*mime).to_owned(), bytes.to_vec()))
                .collect(),
            ..Self::default()
        };
        port.change = Some(SelectionChange::Set {
            mimes: data.iter().map(|(mime, _)| (*mime).to_owned()).collect(),
        });
        port
    }

    pub fn offering_without_data(mimes: &[&str]) -> Self {
        Self {
            change: Some(SelectionChange::Set {
                mimes: mimes.iter().map(|mime| (*mime).to_owned()).collect(),
            }),
            ..Self::default()
        }
    }
}

impl SelectionPort for FakePort {
    fn take_selection_change(&mut self) -> Option<SelectionChange> {
        self.change.take()
    }

    fn read_selection(&mut self, mime: &str) -> io::Result<UnixStream> {
        self.reads.push(mime.to_owned());
        let bytes = self
            .data
            .get(mime)
            .cloned()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "not offered"))?;
        let (reader, mut writer) = UnixStream::pair()?;
        // The owner writes when its client next runs, not while we ask.
        std::thread::spawn(move || {
            let _ = writer.write_all(&bytes);
        });
        Ok(reader)
    }
}

pub fn enabled() -> ClipboardHistoryPolicy {
    ClipboardHistoryPolicy {
        enabled: true,
        ..ClipboardHistoryPolicy::default()
    }
}

pub fn service(policy: ClipboardHistoryPolicy) -> Arc<ClipboardService> {
    let service = Arc::new(ClipboardService::new());
    let engine =
        ClipboardHistoryEngine::new(policy, Arc::new(VolatileClipboardHistoryStore::new()))
            .unwrap();
    service.attach_history_engine(engine).unwrap();
    service
}

pub fn previews(service: &ClipboardService) -> Vec<Option<String>> {
    service
        .history(ClipboardHistoryQuery {
            before: None,
            limit: 10,
        })
        .unwrap()
        .into_iter()
        .map(|entry| entry.text_preview)
        .collect()
}

/// Waits for the history worker until `count` entries exist, or gives up.
pub fn wait_for_entries(service: &ClipboardService, count: usize) -> Vec<Option<String>> {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let found = previews(service);
        if found.len() >= count || Instant::now() >= deadline {
            return found;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
