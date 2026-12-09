// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Core
// Copyright (C) 2026 Alessandro Ceccarelli

use std::path::Path;
use std::time::{Duration, Instant};

use aurea_terminal_core::{SessionEvent, TerminalSession, TerminalSize};

#[test]
fn terminal_size_rejects_empty_grid() {
    assert!(TerminalSize::new(0, 24, 0, 0).is_none());
    assert!(TerminalSize::new(80, 0, 0, 0).is_none());
    assert_eq!(TerminalSize::new(120, 40, 1200, 800).unwrap().columns(), 120);
}

#[test]
fn shell_runs_inside_a_real_pty_and_returns_output() {
    if !Path::new("/bin/sh").exists() {
        return;
    }

    let mut session = TerminalSession::spawn(
        Path::new("/bin/sh"),
        TerminalSize::new(80, 24, 800, 480).unwrap(),
    ).expect("shell should start inside a PTY");

    session.send_input(b"printf 'AUREA_PTY_READY\\n'\n")
        .expect("input should be queued without blocking");

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut received = Vec::new();
    while Instant::now() < deadline {
        match session.try_recv() {
            Some(SessionEvent::Output(bytes)) => {
                received.extend_from_slice(&bytes);
                if received.windows(b"AUREA_PTY_READY".len())
                    .any(|window| window == b"AUREA_PTY_READY") {
                    session.close().expect("shell should be reaped cleanly");
                    return;
                }
            }
            Some(SessionEvent::OutputClosed) => break,
            Some(SessionEvent::OutputError(error)) => panic!("PTY output failed: {error}"),
            None => std::thread::sleep(Duration::from_millis(10)),
        }
    }

    panic!("shell output did not arrive through the PTY: {}", String::from_utf8_lossy(&received));
}
