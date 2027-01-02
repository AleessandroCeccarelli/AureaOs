// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

//! Asking the user for a file without making the window wait: the system
//! file chooser runs on its own thread and the answer is picked up by the
//! window's tick.

use std::sync::{
    Arc,
    mpsc::{self, Receiver, TryRecvError},
};

use aurea_file_chooser_client::{Choice, ChooserError, FileChooser, Filter, OpenRequest};
use aurea_human_interfaces::localization::{ConspectusText, Locale};

/// What Conspectus can open, as the chooser's "Documents" filter, in both
/// letter cases because the portal's globs are case-sensitive.
const DOCUMENT_EXTENSIONS: [&str; 16] = [
    "pdf", "png", "jpg", "jpeg", "bmp", "tif", "tiff", "webp", "avif", "txt", "csv", "tsv", "docx",
    "xlsx", "md", "log",
];

/// The request the window makes, in the user's language.
pub fn open_request(locale: Locale) -> OpenRequest {
    let mut patterns = Vec::new();
    for extension in DOCUMENT_EXTENSIONS {
        patterns.push(format!("*.{extension}"));
        patterns.push(format!("*.{}", extension.to_ascii_uppercase()));
    }
    OpenRequest {
        title: ConspectusText::OpenTitle.resolve(locale).to_owned(),
        filters: vec![
            Filter {
                name: ConspectusText::OpenDocuments.resolve(locale).to_owned(),
                patterns,
            },
            Filter {
                name: ConspectusText::OpenAllFiles.resolve(locale).to_owned(),
                patterns: vec!["*".to_owned()],
            },
        ],
    }
}

/// One question to the chooser, answered later.
pub struct Asking {
    answer: Receiver<Result<Choice, ChooserError>>,
}

/// What came of a question.
pub enum Answer {
    Waiting,
    Chosen(std::path::PathBuf),
    Cancelled,
    Failed,
}

impl Asking {
    /// Starts asking on a new thread.
    pub fn start(chooser: Arc<dyn FileChooser>, request: OpenRequest) -> Self {
        let (send, answer) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = send.send(chooser.open(&request));
        });
        Self { answer }
    }

    pub fn poll(&self) -> Answer {
        match self.answer.try_recv() {
            Ok(Ok(Choice::Chosen(path))) => Answer::Chosen(path),
            Ok(Ok(Choice::Cancelled)) => Answer::Cancelled,
            Ok(Err(_)) | Err(TryRecvError::Disconnected) => Answer::Failed,
            Err(TryRecvError::Empty) => Answer::Waiting,
        }
    }
}
