// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-runtime/src/lib.rs.
use super::*;
use aurea_terminal_core::TerminalSize;
use aurea_terminal_vt::VtParser;

fn apply_bytes(screen: &mut TerminalScreen, parser: &mut VtParser, bytes: &[u8]) {
    for action in parser.advance(bytes).unwrap() {
        screen.apply(&action);
    }
}

#[test]
fn parser_and_screen_are_connected_without_a_renderer_dependency() {
    let mut parser = VtParser::new();
    let mut screen = TerminalScreen::new(2, 12, 4).unwrap();
    apply_bytes(&mut screen, &mut parser, b"hello\r\nworld");
    assert!(screen.visible_text().starts_with("hello"));
    assert!(screen.visible_text().contains("world"));
}

#[test]
fn osc_window_title_is_exposed_as_safe_runtime_metadata() {
    let mut parser = VtParser::new();
    let mut screen = TerminalScreen::new(1, 24, 0).unwrap();
    apply_bytes(&mut screen, &mut parser, b"\x1b]0;Aurea Terminal\x07");

    assert_eq!(screen.metadata().title(), Some("Aurea Terminal"));
    assert_eq!(screen.metadata().icon_name(), Some("Aurea Terminal"));
}

#[test]
fn split_escape_sequences_keep_parser_state_across_runtime_batches() {
    let mut parser = VtParser::new();
    let mut screen = TerminalScreen::new(1, 8, 0).unwrap();
    apply_bytes(&mut screen, &mut parser, b"\x1b[31");
    apply_bytes(&mut screen, &mut parser, b"mR");
    assert_eq!(screen.cell(0, 0).unwrap().text, "R");
    assert_eq!(
        screen.cell(0, 0).unwrap().attributes.foreground,
        aurea_terminal_screen::TerminalColor::Indexed(1)
    );
}

#[test]
fn screen_protocol_modes_drive_keyboard_and_paste_encoding() {
    let mut parser = VtParser::new();
    let mut screen = TerminalScreen::new(1, 8, 0).unwrap();
    apply_bytes(&mut screen, &mut parser, b"\x1b[?1h\x1b[?2004h");
    let mode = KeyboardMode {
        application_cursor: screen.application_cursor_mode(),
        bracketed_paste: screen.bracketed_paste_mode(),
    };
    assert_eq!(
        encode_key(&KeyCode::Up, KeyModifiers::default(), mode),
        b"\x1bOA"
    );
    assert_eq!(encode_paste("dato", mode), b"\x1b[200~dato\x1b[201~");
    apply_bytes(&mut screen, &mut parser, b"\x1b[?1l\x1b[?2004l");
    assert!(!screen.application_cursor_mode());
    assert!(!screen.bracketed_paste_mode());
}

#[test]
fn real_pty_session_round_trips_child_output_and_exit_status() {
    let size = TerminalSize::new(24, 80, 800, 384).unwrap();
    let mut runtime = TerminalRuntime::spawn(Path::new("/bin/sh"), size, 128).unwrap();
    runtime
        .send_input(b"printf 'AUREA_RUNTIME_OK\\n'; exit 7\n")
        .unwrap();

    for _ in 0..200 {
        runtime.poll_pending().unwrap();
        if runtime.exit().is_some() && runtime.output_closed() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }

    assert!(runtime.screen().export_text().contains("AUREA_RUNTIME_OK"));
    assert_eq!(runtime.exit().and_then(|exit| exit.code), Some(7));
    assert!(runtime.output_closed());
    assert!(runtime.send_input(b"must-not-be-queued").is_err());
}

#[test]
fn large_pty_output_is_backpressured_without_losing_terminal_bytes() {
    const OUTPUT_BYTES: usize = 1024 * 1024;
    let size = TerminalSize::new(8, 80, 800, 128).unwrap();
    let mut runtime = TerminalRuntime::spawn(Path::new("/bin/sh"), size, 64).unwrap();
    runtime
        .send_input(
            b"head -c 1048576 /dev/zero | tr '\\000' 'x'; printf '\\nAUREA_BACK''PRESSURE_OK\\n'\n",
        )
        .unwrap();

    let mut received_bytes = 0usize;
    for _ in 0..20_000 {
        let update = runtime.poll(4).unwrap();
        received_bytes = received_bytes.saturating_add(update.output_bytes);
        if received_bytes >= OUTPUT_BYTES
            && runtime
                .screen()
                .export_text()
                .contains("AUREA_BACKPRESSURE_OK")
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }

    assert!(received_bytes >= OUTPUT_BYTES);
    assert!(
        runtime
            .screen()
            .export_text()
            .contains("AUREA_BACKPRESSURE_OK")
    );
    runtime.close().unwrap();
}

#[test]
fn committed_text_is_forwarded_as_utf8_without_key_reencoding() {
    let size = TerminalSize::new(24, 80, 800, 384).unwrap();
    let mut runtime = TerminalRuntime::spawn(Path::new("/bin/sh"), size, 32).unwrap();
    runtime.send_text("printf 'AUREA_TEXT_è🙂\\n'").unwrap();
    runtime
        .send_key(&KeyCode::Enter, KeyModifiers::default())
        .unwrap();

    for _ in 0..200 {
        runtime.poll_pending().unwrap();
        if runtime.screen().export_text().contains("AUREA_TEXT_è🙂") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }

    assert!(runtime.screen().export_text().contains("AUREA_TEXT_è🙂"));
    runtime.close().unwrap();
}

#[test]
fn close_preserves_exit_status_when_child_exited_before_poll() {
    let size = TerminalSize::new(24, 80, 800, 384).unwrap();
    let mut runtime = TerminalRuntime::spawn(Path::new("/bin/sh"), size, 16).unwrap();
    runtime.send_input(b"exit 9\n").unwrap();

    // Observe process termination at the session boundary without
    // consuming the runtime's queued Exited event. This removes scheduler
    // timing from the test while preserving the close-before-runtime-poll
    // scenario the regression is intended to cover.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        if runtime.session.try_wait().unwrap().is_some() {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "terminal child did not exit within the test deadline"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    runtime.close().unwrap();

    assert_eq!(runtime.exit().and_then(|exit| exit.code), Some(9));
}

#[test]
fn zero_budget_poll_does_not_advance_screen_revision() {
    let size = TerminalSize::new(24, 80, 0, 0).unwrap();
    let mut runtime = TerminalRuntime::spawn(Path::new("/bin/sh"), size, 16).unwrap();
    let revision = runtime.screen_revision();
    let update = runtime.poll(0).unwrap();
    assert!(!update.screen_changed);
    assert_eq!(update.screen_revision, revision);
    assert_eq!(runtime.screen_revision(), revision);
    runtime.close().unwrap();
}

#[test]
fn default_poll_budget_is_bounded() {
    assert_eq!(DEFAULT_POLL_EVENT_BUDGET, 32);
    assert_eq!(MAX_POLL_EVENT_BUDGET, 256);
    let size = TerminalSize::new(24, 80, 0, 0).unwrap();
    assert_eq!(size.rows(), 24);
}

#[test]
fn a_tab_can_start_in_a_given_directory_and_report_its_directory() {
    let size = TerminalSize::new(8, 80, 800, 128).unwrap();
    let directory = std::fs::canonicalize("/tmp").unwrap();
    let mut runtime =
        TerminalRuntime::spawn_configured_in(size, 16, Some(directory.as_path())).unwrap();
    let reported = runtime
        .working_directory()
        .and_then(|path| std::fs::canonicalize(path).ok());
    assert_eq!(reported, Some(directory));
    runtime.close().unwrap();
}

#[test]
fn resetting_the_screen_clears_text_modes_and_history() {
    let size = TerminalSize::new(4, 20, 200, 64).unwrap();
    let mut runtime = TerminalRuntime::spawn(Path::new("/bin/sh"), size, 16).unwrap();
    runtime
        .send_input(b"printf 'BEFORE_RESET\\n'; printf '\\033[?2004h'\n")
        .unwrap();
    for _ in 0..200 {
        runtime.poll_pending().unwrap();
        if runtime.screen().export_text().contains("BEFORE_RESET")
            && runtime.screen().bracketed_paste_mode()
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(runtime.screen().bracketed_paste_mode());
    runtime.reset_screen();
    assert!(!runtime.screen().bracketed_paste_mode());
    assert!(!runtime.screen().export_text().contains("BEFORE_RESET"));
    runtime.close().unwrap();
}

#[test]
fn a_paste_far_larger_than_the_session_queue_reaches_the_shell_complete() {
    // 200 000 lines, about 1.4 MB: well past one 64 KiB chunk and past the
    // whole 4 MiB of queue slots once the shell is slow to read.
    const LINES: usize = 200_000;
    let size = TerminalSize::new(8, 80, 800, 128).unwrap();
    let mut runtime = TerminalRuntime::spawn(Path::new("/bin/sh"), size, 64).unwrap();
    let directory = std::env::temp_dir().join(format!("aurea-paste-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let target = directory.join("pasted.txt");
    runtime
        .send_input(format!("stty -echo; cat > '{}'\n", target.display()).as_bytes())
        .unwrap();
    let mut text = String::new();
    for line in 0..LINES {
        text.push_str(&format!("line {line:07}\n"));
    }
    runtime.send_input(text.as_bytes()).unwrap();
    runtime.send_input(&[0x04]).unwrap();
    for _ in 0..40_000 {
        runtime.poll(8).unwrap();
        if runtime.pending_input_bytes() == 0
            && std::fs::metadata(&target).is_ok_and(|meta| meta.len() as usize >= text.len())
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let written = std::fs::read_to_string(&target).unwrap();
    assert_eq!(written.len(), text.len());
    assert_eq!(written, text);
    assert_eq!(runtime.pending_input_bytes(), 0);
    runtime.close().unwrap();
    std::fs::remove_dir_all(&directory).ok();
}
