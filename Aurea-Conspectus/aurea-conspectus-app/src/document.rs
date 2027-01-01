// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{fs, io::Read, path::Path, sync::Arc};

use aurea_conspectus_core::{DocumentError, DocumentKind, PageSize, PageSource, detect_kind};
use aurea_conspectus_pdf::PdfDocument;
use aurea_human_interfaces::localization::ConspectusText;

/// The biggest file the window loads, in bytes.
pub const MAX_FILE_BYTES: u64 = 512 * 1024 * 1024;

/// A document ready to be shown.
pub struct Opened {
    pub name: String,
    pub source: Arc<dyn PageSource + Send + Sync>,
    pub sizes: Vec<PageSize>,
}

/// What opening a file came to.
pub enum Outcome {
    Opened(Opened),
    /// The file is protected; the bytes are kept to try a password on.
    NeedsPassword {
        name: String,
        bytes: Vec<u8>,
        /// A password was tried and did not open the file.
        wrong: bool,
    },
    Failed {
        name: String,
        text: ConspectusText,
    },
}

/// The label that tells the user why a file did not open.
pub fn text_for(error: &DocumentError) -> ConspectusText {
    match error {
        DocumentError::Empty => ConspectusText::EmptyFile,
        DocumentError::Unsupported => ConspectusText::UnsupportedFile,
        DocumentError::TooLarge => ConspectusText::FileTooLarge,
        DocumentError::UnsupportedEncryption => ConspectusText::UnsupportedEncryption,
        _ => ConspectusText::DamagedFile,
    }
}

/// Opens the file at `path`.
pub fn open(path: &Path) -> Outcome {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let failed = |text| Outcome::Failed {
        name: name.clone(),
        text,
    };
    let Ok(file) = fs::File::open(path) else {
        return failed(ConspectusText::DamagedFile);
    };
    let Ok(meta) = file.metadata() else {
        return failed(ConspectusText::DamagedFile);
    };
    if meta.len() == 0 {
        return failed(ConspectusText::EmptyFile);
    }
    if meta.len() > MAX_FILE_BYTES {
        return failed(ConspectusText::FileTooLarge);
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    if file.take(MAX_FILE_BYTES).read_to_end(&mut bytes).is_err() {
        return failed(ConspectusText::DamagedFile);
    }
    open_bytes(name, bytes)
}

/// Opens a document already in memory.
pub fn open_bytes(name: String, bytes: Vec<u8>) -> Outcome {
    let head = &bytes[..bytes.len().min(512)];
    match detect_kind(&name, head) {
        Some(DocumentKind::Pdf) => finish_pdf(name, PdfDocument::open(bytes.clone()), bytes),
        // Images, text and Office documents have readers of their own; the
        // window does not show them yet.
        Some(_) => Outcome::Failed {
            name,
            text: ConspectusText::NotShownYet,
        },
        None => Outcome::Failed {
            name,
            text: ConspectusText::UnsupportedFile,
        },
    }
}

/// Tries `password` on a protected PDF.
pub fn open_with_password(name: String, bytes: Vec<u8>, password: &str) -> Outcome {
    let result = PdfDocument::open_with_password(bytes.clone(), password);
    finish_pdf(name, result, bytes)
}

fn finish_pdf(name: String, result: Result<PdfDocument, DocumentError>, bytes: Vec<u8>) -> Outcome {
    match result {
        Ok(document) => {
            let count = document.page_count();
            let sizes: Vec<PageSize> = (0..count).filter_map(|p| document.page_size(p)).collect();
            if sizes.len() != count || count == 0 {
                return Outcome::Failed {
                    name,
                    text: ConspectusText::DamagedFile,
                };
            }
            Outcome::Opened(Opened {
                name,
                source: Arc::new(document),
                sizes,
            })
        }
        Err(error @ (DocumentError::PasswordRequired | DocumentError::WrongPassword)) => {
            Outcome::NeedsPassword {
                wrong: error == DocumentError::WrongPassword,
                name,
                bytes,
            }
        }
        Err(error) => Outcome::Failed {
            name,
            text: text_for(&error),
        },
    }
}
