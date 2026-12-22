// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

use std::sync::Mutex;

use super::*;

#[test]
fn parses_plain_and_muted_volume() {
    assert_eq!(
        parse_wpctl_volume("Volume: 0.45\n"),
        Ok(VolumeState {
            percent: 45,
            muted: false
        })
    );
    assert_eq!(
        parse_wpctl_volume("Volume: 0.30 [MUTED]"),
        Ok(VolumeState {
            percent: 30,
            muted: true
        })
    );
}

#[test]
fn volume_above_one_hundred_percent_is_capped() {
    assert_eq!(parse_wpctl_volume("Volume: 1.50").unwrap().percent, 100);
}

#[test]
fn garbage_is_a_bad_reply() {
    for text in [
        "",
        "hello",
        "Volume:",
        "Volume: abc",
        "Volume: -1.0",
        "Volume: NaN",
    ] {
        assert_eq!(
            parse_wpctl_volume(text),
            Err(VolumeError::BadReply),
            "{text}"
        );
    }
}

#[derive(Default)]
struct Recorder {
    calls: Mutex<Vec<String>>,
    reply: String,
}

impl CommandRunner for Recorder {
    fn run(&self, program: &str, args: &[&str]) -> Result<String, VolumeError> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("{program} {}", args.join(" ")));
        Ok(self.reply.clone())
    }
}

#[test]
fn commands_target_the_default_sink() {
    let backend = WpctlVolume::with_runner(Recorder {
        reply: "Volume: 0.50".into(),
        ..Default::default()
    });
    assert_eq!(backend.state().unwrap().percent, 50);
    backend.set_percent(65).unwrap();
    backend.set_percent(250).unwrap();
    backend.toggle_mute().unwrap();
    let calls = backend.runner.calls.lock().unwrap().clone();
    assert_eq!(
        calls,
        [
            "wpctl get-volume @DEFAULT_AUDIO_SINK@",
            "wpctl set-volume @DEFAULT_AUDIO_SINK@ 0.65",
            "wpctl set-volume @DEFAULT_AUDIO_SINK@ 1.00",
            "wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle",
        ]
    );
}

#[test]
fn missing_wpctl_is_unavailable() {
    struct Missing;
    impl CommandRunner for Missing {
        fn run(&self, _: &str, _: &[&str]) -> Result<String, VolumeError> {
            Err(VolumeError::Unavailable)
        }
    }
    assert_eq!(
        WpctlVolume::with_runner(Missing).state(),
        Err(VolumeError::Unavailable)
    );
}
