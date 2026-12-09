// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Core
// Copyright (C) 2026 Alessandro Ceccarelli

use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::thread::{self, JoinHandle};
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

/// One independent login shell, PTY and pair of bounded I/O pipelines.
pub struct TerminalSession {
    child: Child,
    pty: PtyPair,
    input: SyncSender<Vec<u8>>,
    output: Receiver<SessionEvent>,
    closed: bool,
}

impl TerminalSession {
    /// Resolve the session's configured shell, then start it as a login shell.
    pub fn spawn_configured(size: TerminalSize) -> SessionResult<Self> {
        let shell = std::env::var_os("SHELL")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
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

    /// Start a specific executable as a login shell.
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

        // SAFETY: this pre-exec closure uses only async-signal-safe libc calls.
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
        // Drop the parent's extra slave handle so EOF/EIO is observable when
        // the child and its descendants close their controlling terminal.
        pty.close_slave();

        let master_reader = match pty.master().try_clone() {
            Ok(file) => file,
            Err(error) => {
                terminate_failed_spawn(&mut child);
                return Err(SessionError::from(error));
            }
        };
        let master_writer = match pty.master().try_clone() {
            Ok(file) => file,
            Err(error) => {
                terminate_failed_spawn(&mut child);
                return Err(SessionError::from(error));
            }
        };

        let (output_tx, output) = mpsc::sync_channel(OUTPUT_QUEUE_DEPTH);
        if let Err(error) = spawn_output_worker(master_reader, output_tx) {
            terminate_failed_spawn(&mut child);
            return Err(SessionError::from(error));
        }

        let (input, input_rx) = mpsc::sync_channel(INPUT_QUEUE_DEPTH);
        if let Err(error) = spawn_input_worker(master_writer, input_rx) {
            terminate_failed_spawn(&mut child);
            return Err(SessionError::from(error));
        }

        Ok(Self { child, pty, input, output, closed: false })
    }

    /// Queue bytes without waiting for the PTY writer or graphical event loop.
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

    /// Drain one buffered output event without waiting.
    pub fn try_recv(&self) -> Option<SessionEvent> {
        self.output.try_recv().ok()
    }

    /// Apply new cell and pixel dimensions to the PTY.
    pub fn resize(&self, size: TerminalSize) -> SessionResult<()> {
        self.pty.resize(size)?;
        Ok(())
    }

    /// Check process state without blocking the caller.
    pub fn try_wait(&mut self) -> SessionResult<Option<ExitStatus>> {
        self.child.try_wait().map_err(SessionError::from)
    }

    /// Hang up the session process group and reap its leader.
    pub fn close(&mut self) -> SessionResult<()> {
        if self.closed { return Ok(()); }
        self.closed = true;

        if self.child.try_wait()?.is_none() {
            let process_group = -(self.child.id() as libc::pid_t);
            // SAFETY: a negative pid targets only this session's process group.
            let result = unsafe { libc::kill(process_group, libc::SIGHUP) };
            if result == -1 {
                let error = io::Error::last_os_error();
                if error.raw_os_error() != Some(libc::ESRCH) {
                    let _ = unsafe { libc::kill(process_group, libc::SIGTERM) };
                }
            }

            for _ in 0..20 {
                if self.child.try_wait()?.is_some() { return Ok(()); }
                thread::sleep(Duration::from_millis(25));
            }

            if self.child.try_wait()?.is_none() {
                let _ = unsafe { libc::kill(process_group, libc::SIGTERM) };
                for _ in 0..10 {
                    if self.child.try_wait()?.is_some() { return Ok(()); }
                    thread::sleep(Duration::from_millis(25));
                }
                let _ = unsafe { libc::kill(process_group, libc::SIGKILL) };
                self.child.wait()?;
            }
        }
        Ok(())
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) { let _ = self.close(); }
}

fn is_executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.is_absolute()
        && std::fs::metadata(path)
            .map(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
}

fn terminate_failed_spawn(child: &mut Child) {
    let process_group = -(child.id() as libc::pid_t);
    // SAFETY: this PID belongs to the just-created, isolated PTY session.
    let _ = unsafe { libc::kill(process_group, libc::SIGKILL) };
    let _ = child.wait();
}

fn spawn_output_worker(
    mut reader: File,
    output: SyncSender<SessionEvent>,
) -> io::Result<JoinHandle<()>> {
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
}

fn spawn_input_worker(
    mut writer: File,
    input: Receiver<Vec<u8>>,
) -> io::Result<JoinHandle<()>> {
    thread::Builder::new()
        .name("aurea-terminal-input".into())
        .spawn(move || {
            while let Ok(bytes) = input.recv() {
                if writer.write_all(&bytes).is_err() { break; }
            }
        })
}
