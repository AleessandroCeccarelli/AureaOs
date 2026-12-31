// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Quick Look
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::PreviewKind;

/// Why a preview shows an information card instead of the content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unavailable {
    /// The system has no media playback runtime yet.
    MediaPlaybackNotReady,
    /// There is no reader for this format yet.
    ReaderNotReady,
}

/// What Quick Look can honestly show for a kind of file today.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Support {
    /// The content itself.
    Content,
    /// Only name, size, type and dates, with the reason. The interface must
    /// say why and must not show playback or page controls that do not work.
    InformationCard(Unavailable),
}

/// Today's support. When a media runtime or a reader arrives this table
/// changes and nothing else does.
pub fn support(kind: PreviewKind) -> Support {
    match kind {
        PreviewKind::Image
        | PreviewKind::Pdf
        | PreviewKind::Text
        | PreviewKind::Word
        | PreviewKind::Spreadsheet => Support::Content,
        PreviewKind::Presentation => Support::InformationCard(Unavailable::ReaderNotReady),
        PreviewKind::Audio | PreviewKind::Video => {
            Support::InformationCard(Unavailable::MediaPlaybackNotReady)
        }
    }
}
