// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Quick Look
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_quicklook::{PreviewKind, Support, Unavailable, support};

#[test]
fn documents_images_and_text_show_their_content() {
    for kind in [
        PreviewKind::Image,
        PreviewKind::Pdf,
        PreviewKind::Text,
        PreviewKind::Word,
        PreviewKind::Spreadsheet,
    ] {
        assert_eq!(support(kind), Support::Content, "{kind:?}");
    }
}

#[test]
fn audio_and_video_say_honestly_that_playback_is_not_ready() {
    for kind in [PreviewKind::Audio, PreviewKind::Video] {
        assert_eq!(
            support(kind),
            Support::InformationCard(Unavailable::MediaPlaybackNotReady)
        );
    }
}

#[test]
fn presentations_wait_for_their_reader() {
    assert_eq!(
        support(PreviewKind::Presentation),
        Support::InformationCard(Unavailable::ReaderNotReady)
    );
}
