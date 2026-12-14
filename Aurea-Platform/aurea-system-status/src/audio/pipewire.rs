// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Read-only PipeWire session endpoint availability monitor.
//!
//! PipeWire is a native socket service rather than a D-Bus service. This
//! adapter checks the standard per-user endpoint and does not infer that an
//! audio device is selected, unmuted or producing sound.

use std::{
    env,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

const POLL_INTERVAL: Duration = Duration::from_secs(3);

/// Availability of the per-user PipeWire socket endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AudioServiceStatus {
    /// The standard PipeWire socket exists in the user's runtime directory.
    Available,
    /// The endpoint is absent or the runtime directory is unknown.
    #[default]
    Unavailable,
}

/// Owns the read-only PipeWire endpoint monitor.
pub struct AudioServiceMonitor {
    receiver: Receiver<AudioServiceStatus>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl AudioServiceMonitor {
    /// Starts monitoring without blocking session startup.
    pub fn start() -> std::io::Result<Self> {
        let (sender, receiver) = mpsc::sync_channel(1);
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let worker = thread::Builder::new()
            .name("aurea-audio-status".into())
            .spawn(move || run_monitor(sender, worker_stop))?;
        Ok(Self {
            receiver,
            stop,
            worker: Some(worker),
        })
    }

    /// Reads the newest endpoint availability without blocking the Shell loop.
    pub fn try_recv(&self) -> Result<AudioServiceStatus, mpsc::TryRecvError> {
        self.receiver.try_recv()
    }
}

impl Drop for AudioServiceMonitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        drop(self.worker.take());
    }
}

fn pipewire_socket_path() -> Option<PathBuf> {
    env::var_os("XDG_RUNTIME_DIR").map(|runtime| PathBuf::from(runtime).join("pipewire-0"))
}

fn read_status() -> AudioServiceStatus {
    match pipewire_socket_path().and_then(|path| std::fs::metadata(path).ok()) {
        Some(metadata) if metadata.file_type().is_socket() => AudioServiceStatus::Available,
        _ => AudioServiceStatus::Unavailable,
    }
}

fn run_monitor(sender: SyncSender<AudioServiceStatus>, stop: Arc<AtomicBool>) {
    let mut previous = None;
    while !stop.load(Ordering::Acquire) {
        let status = read_status();
        if previous != Some(status) {
            match sender.try_send(status) {
                Ok(()) => previous = Some(status),
                Err(mpsc::TrySendError::Full(_)) => previous = None,
                Err(mpsc::TrySendError::Disconnected(_)) => return,
            }
        }
        let mut elapsed = Duration::ZERO;
        while elapsed < POLL_INTERVAL && !stop.load(Ordering::Acquire) {
            thread::sleep(Duration::from_millis(100));
            elapsed += Duration::from_millis(100);
        }
    }
}

#[cfg(unix)]
use std::os::unix::fs::FileTypeExt;
