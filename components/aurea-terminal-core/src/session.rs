// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Core
// Copyright (C) 2026 Alessandro Ceccarelli

use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::thread;
use std::time::Duration;

use crate::{PtyPair, SessionError, SessionResult, TerminalSize};

const OUTPUT_CHUNK_BYTES: usize = 8 * 1024;
const OUTPUT_QUEUE_DEPTH: usize = 64;
const INPUT_QUEUE_DEPTH: usize = 64;
const MAX_INPUT_CHUNK_BYTES: usize = 64 * 1024;

/// Events emitted by the session's bounded output channel.
#[derive(Debug)]
pub enum SessionEvent {
    Output(Vec<u8>),
    OutputClosed,
    OutputError(String),
}

/// One independent shell process, PTY and pair of bounded I/O pipelines.
pub struct TerminalSession {
    child: Child,
    pty: PtyPair,
    input: SyncSender<Vec<u8>>,
    output: Receiver<SessionEvent>,
    closed: bool,
}

impl TerminalSession {
    /// Start the configured login shell, falling back to /bin/bash and /bin/sh.
    pub fn spawn_configured(size: TerminalSize) -> SessionResult<Self> {
        let shell = std::env::var_os("SHELL")
            .filter(|value| !value.is_empty())
            .map(std::path::PathBuf::from)
            .filter(|path| is_executable_file(path))
            .or_else(|| {
                ["/bin/bash", "/bin/sh"]
                    .into_iter()
                    .map(Path::new)
                    .find(|path| is_executable_file(path))
                    .map(Path::to_path_buf)
            })
            .ok_or(SessionError::InvalidShell)?;
        Self::spawn(&shell, size)
    }

    /// Start a specific executable as a login shell. Primarily useful for
    /// deterministic integration and session tests.
    pub fn spawn(shell: &Path, size: TerminalSize) -> SessionResult<Self> {
        if !is_executable_file(shell) {
            return Err(SessionError::InvalidShell);
        }

        let mut pty = PtyPair::open(size)?;
        let slave_stdin = pty.slave().try_clone()?;
        let slave_stdout = pty.slave().try_clone()?;
        let slave_stderr = pty.slave().try_clone()?;
        let slave_fd = pty.slave().as_raw_fd();

        let mut command = Command::new(shell);
        command.arg("-l")
            .env("TERM", "xterm-256color")
            .env("COLORTERM", "truecolor")
            .env("AUREA_TERMINAL", "1")
            .stdin(Stdio::from(slave_stdin))
            .stdout(Stdio::from(slave_stdout))
            .stderr(Stdio::from(slave_stderr));

        // SAFETY: the pre-exec closure performs only async-signal-safe libc
        // calls before exec. The slave descriptor remains open in the child.
        unsafe {
            command.pre_exec(move || {
                if libc::setsid() == -1 {
                    return Err(io::Error::last_os_error());
                }
                if libc::ioctl(slave_fd, libc::TIOCSCTTY, 0) == -1 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }

        let child = command.spawn()?;
        pty.close_slave();
        let master_reader = pty.master().try_clone()?;
        let master_writer = pty.master().try_clone()?;

        let (output_tx, output) = mpsc::sync_channel(OUTPUT_QUEUE_DEPTH);
        spawn_output_worker(master_reader, output_tx);

        let (input, input_rx) = mpsc::sync_channel(INPUT_QUEUE_DEPTH);
        spawn_input_worker(master_writer, input_rx);

        Ok(Self { child, pty, input, output, closed: false })
    }

    /// Queue input without blocking the graphical event loop.
    pub fn send_input(&self, bytes: &[u8]) -> SessionResult<()> {
        if self.closed { return Err(SessionError::SessionClosed); }
        if bytes.len() > MAX_INPUT_CHUNK_BYTES {
            return Err(SessionError::InputTooLarge {
                actual: bytes.len(),
                maximum: MAX_INPUT_CHUNK_BYTES,
            });
        }
        if bytes.is_empty() { return Ok(()); }
        match self.input.try_send(bytes.to_vec()) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => Err(SessionError::InputQueueFull),
            Err(TrySendError::Disconnected(_)) => Err(SessionError::SessionClosed),
        }
    }

    /// Drain one already-buffered output event without waiting.
    pub fn try_recv(&self) -> Option<SessionEvent> {
        self.output.try_recv().ok()
    }

    /// Propagate the new character-grid and pixel dimensions to the PTY.
    pub fn resize(&self, size: TerminalSize) -> SessionResult<()> {
        self.pty.resize(size)?;
        Ok(())
    }

    /// Poll the child without blocking the UI thread.
    pub fn try_wait(&mut self) -> SessionResult<Option<ExitStatus>> {
        self.child.try_wait().map_err(SessionError::from)
    }

    /// Request graceful termination, then reap the child.
    pub fn close(&mut self) -> SessionResult<()> {
        if self.closed { return Ok(()); }
        self.closed = true;
        if self.child.try_wait()?.is_none() {
            // SIGHUP mirrors the controlling-terminal hangup used by terminal
            // emulators when a tab is closed.
            let result = unsafe { libc::kill(-(self.child.id() as libc::pid_t), libc::SIGHUP) };
            if result == -1 {
                let error = io::Error::last_os_error();
                if error.raw_os_error() != Some(libc::ESRCH) {
                    let _ = self.child.kill();
                }
            }
            for _ in 0..20 {
                if self.child.try_wait()?.is_some() { return Ok(()); }
                thread::sleep(Duration::from_millis(25));
            }
            if self.child.try_wait()?.is_none() {
                let _ = unsafe { libc::kill(-(self.child.id() as libc::pid_t), libc::SIGTERM) };
                for _ in 0..10 {
                    if self.child.try_wait()?.is_some() { return Ok(()); }
                    thread::sleep(Duration::from_millis(25));
                }
                let _ = unsafe { libc::kill(-(self.child.id() as libc::pid_t), libc::SIGKILL) };
                self.child.wait()?;
            }
        }
        Ok(())
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

fn is_executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.is_absolute()
        && std::fs::metadata(path)
            .map(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
}

fn spawn_output_worker(mut reader: File, output: SyncSender<SessionEvent>) {
    thread::Builder::new()
        .name("aurea-terminal-output".into())
        .spawn(move || {
            let mut buffer = [0_u8; OUTPUT_CHUNK_BYTES];
            loop {
                match reader.read(&mut buffer) {
                    Ok(0) => {
                        let _ = output.send(SessionEvent::OutputClosed);
                        break;
                    }
                    Ok(length) => {
                        if output.send(SessionEvent::Output(buffer[..length].to_vec())).is_err() {
                            break;
                        }
                    }
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    Err(error) if error.raw_os_error() == Some(libc::EIO) => {
                        let _ = output.send(SessionEvent::OutputClosed);
                        break;
                    }
                    Err(error) => {
                        let _ = output.send(SessionEvent::OutputError(error.to_string()));
                        break;
                    }
                }
            }
        })
        .expect("failed to start Aurea Terminal output worker");
}

fn spawn_input_worker(mut writer: File, input: Receiver<Vec<u8>>) {
    thread::Builder::new()
        .name("aurea-terminal-input".into())
        .spawn(move || {
            while let Ok(bytes) = input.recv() {
                if let Err(error) = writer.write_all(&bytes) {
                    if error.raw_os_error() == Some(libc::EIO) { break; }
                    // A broken PTY ends this input worker; the session reports
                    // process/output closure through its normal lifecycle.
                    break;
                }
            }
        })
        .expect("failed to start Aurea Terminal input worker");
}
