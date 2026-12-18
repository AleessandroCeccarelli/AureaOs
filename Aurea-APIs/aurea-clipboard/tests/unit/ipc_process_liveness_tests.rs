// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard IPC process liveness tests
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

fn own_start_time() -> u64 {
    read_process_start_time(Path::new("/proc/self/stat")).expect("own procfs stat is readable")
}

#[test]
fn the_running_process_instance_is_alive() {
    assert!(process_is_alive(std::process::id(), own_start_time()));
}

#[test]
fn a_recycled_pid_with_another_start_time_is_not_the_same_process() {
    assert!(!process_is_alive(
        std::process::id(),
        own_start_time().wrapping_add(1)
    ));
}

#[test]
fn a_missing_process_is_not_alive() {
    assert!(!process_is_alive(u32::MAX, 1));
}
