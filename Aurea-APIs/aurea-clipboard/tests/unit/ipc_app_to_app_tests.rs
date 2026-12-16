// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard IPC
// Copyright (C) 2026 Alessandro Ceccarelli

//! Cross-process contract tests for the shared application Clipboard.

use super::*;
use aurea_desktop_api::clipboard::{
    ApplicationClipboardTextExt, ClipboardContentClassification, ClipboardTransferEvent,
};

#[test]
fn one_application_can_paste_text_published_by_another_application() {
    let directory = private_runtime_directory();
    let socket = directory.join("clipboard.sock");
    let service = Arc::new(ClipboardService::new());
    let resolver = Arc::new(AuthenticatedUnixCallerResolver::new(
        Box::new(TestSessionProvider),
        Box::new(TestApplicationResolver),
    ));
    let permissions: Arc<dyn PermissionBroker> = Arc::new(TestPermissionBroker);
    let runtime = ClipboardIpcRuntime::start(&socket, Arc::clone(&service), resolver, permissions)
        .expect("system Clipboard IPC listener should start");

    // Each application owns an independent Unix connection. The server
    // derives the peer identity for both; neither client supplies an app ID.
    let writer = UnixClipboardApplication::new(&socket);
    let reader = UnixClipboardApplication::new(&socket);
    let expected = "Testo copiato nell'applicazione sorgente e incollato nella destinazione";

    writer
        .write_text(expected, ClipboardContentClassification::General)
        .expect("source application should publish its text offer");

    let stream = reader
        .request_text_paste()
        .expect("destination application should read the shared selection");
    let mut actual = Vec::new();
    loop {
        match stream
            .recv_timeout(std::time::Duration::from_secs(3))
            .expect("clipboard transfer should make progress")
        {
            ClipboardTransferEvent::Chunk(bytes) => actual.extend_from_slice(&bytes),
            ClipboardTransferEvent::Finished => break,
            ClipboardTransferEvent::Failed(error) => {
                panic!("destination application read failed: {error:?}")
            }
        }
    }

    assert_eq!(
        String::from_utf8(actual).expect("Clipboard text must remain valid UTF-8"),
        expected
    );

    drop(reader);
    drop(writer);
    runtime.shutdown().expect("Clipboard IPC should stop cleanly");
    assert!(!socket.exists());
    fs::remove_dir_all(directory).unwrap();
}
