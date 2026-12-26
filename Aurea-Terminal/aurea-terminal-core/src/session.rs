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
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::{PtyPair, SessionError, SessionResult, TerminalGeometry, TerminalSize};

const OUTPUT_CHUNK_BYTES: usize = 8 * 1024;
// 64 fixed 8 KiB chunks cap queued PTY output at 512 KiB per session.
// The output worker intentionally blocks on a full queue: this propagates
// pressure back through the PTY to the child instead of allocating without
// bound or dropping terminal bytes. The UI thread only drains with try_recv.
const OUTPUT_QUEUE_DEPTH: usize = 64;
const INPUT_QUEUE_DEPTH: usize = 64;
/// Largest single write accepted by [`TerminalSession::send_input`]; larger
/// input is split by the caller (the runtime does it for pastes).
pub const MAX_INPUT_CHUNK_BYTES: usize = 64 * 1024;

/// Events emitted by the session's bounded output channel.
#[derive(Debug)]
pub enum SessionEvent {
    Output(Vec<u8>),
    OutputClosed,
    OutputError(String),
    InputError(String),
    Exited(ExitStatus),
}

/// One independent shell process, PTY and pair of bounded I/O pipelines.
pub struct TerminalSession {
    child: Option<Child>,
    exit_status: Option<ExitStatus>,
    pty: PtyPair,
    input: Option<SyncSender<Vec<u8>>>,
    output: Receiver<SessionEvent>,
    output_tx: SyncSender<SessionEvent>,
    closed: bool,
}

impl TerminalSession {
    /// Process id of the shell, while it runs.
    pub fn process_id(&self) -> Option<u32> {
        self.child.as_ref().map(Child::id)
    }

    /// Current directory of the shell, read from `/proc`.
    pub fn working_directory(&self) -> Option<std::path::PathBuf> {
        std::fs::read_link(format!("/proc/{}/cwd", self.process_id()?)).ok()
    }

    /// Start the configured login shell, falling back to /bin/bash and /bin/sh.
    pub fn spawn_configured(size: TerminalSize) -> SessionResult<Self> {
        Self::spawn_configured_in(size, None)
    }

    /// Like [`Self::spawn_configured`], starting in `directory` when given.
    pub fn spawn_configured_in(
        size: TerminalSize,
        directory: Option<&Path>,
    ) -> SessionResult<Self> {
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
        Self::spawn_in(&shell, size, directory)
    }

    /// Start a specific executable as a login shell. Primarily useful for
    /// deterministic integration and session tests.
    pub fn spawn(shell: &Path, size: TerminalSize) -> SessionResult<Self> {
        Self::spawn_in(shell, size, None)
    }

    /// Like [`Self::spawn`], starting in `directory` when given. A directory
    /// that no longer exists is ignored so a duplicated tab still opens.
    pub fn spawn_in(
        shell: &Path,
        size: TerminalSize,
        directory: Option<&Path>,
    ) -> SessionResult<Self> {
        if !is_executable_file(shell) {
            return Err(SessionError::InvalidShell);
        }

        let mut pty = PtyPair::open(size)?;
        let slave_stdin = pty.slave().try_clone()?;
        let slave_stdout = pty.slave().try_clone()?;
        let slave_stderr = pty.slave().try_clone()?;
        let slave_fd = pty.slave().as_raw_fd();

        // Acquire every fallible PTY descriptor before spawning the child.
        // Once spawn succeeds, no descriptor-clone error may return early and
        // leave a live shell behind without a session owner.
        let master_reader = pty.master().try_clone()?;
        let master_writer = pty.master().try_clone()?;

        let mut command = Command::new(shell);
        command
            .arg("-l")
            .env("TERM", "xterm-256color")
            .env("COLORTERM", "truecolor")
            .env("AUREA_TERMINAL", "1")
            .stdin(Stdio::from(slave_stdin))
            .stdout(Stdio::from(slave_stdout))
            .stderr(Stdio::from(slave_stderr));
        if let Some(directory) = directory.filter(|path| path.is_dir()) {
            command.current_dir(directory);
        }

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

        let mut child = command.spawn()?;
        pty.close_slave();

        let (output_tx, output) = mpsc::sync_channel(OUTPUT_QUEUE_DEPTH);
        if let Err(error) = spawn_output_worker(master_reader, output_tx.clone()) {
            terminate_spawned_child(&mut child);
            return Err(SessionError::Io(error));
        }

        let (input, input_rx) = mpsc::sync_channel(INPUT_QUEUE_DEPTH);
        if let Err(error) = spawn_input_worker(master_writer, input_rx, output_tx.clone()) {
            terminate_spawned_child(&mut child);
            return Err(SessionError::Io(error));
        }

        Ok(Self {
            child: Some(child),
            exit_status: None,
            pty,
            input: Some(input),
            output,
            output_tx,
            closed: false,
        })
    }

    /// Queue input without blocking the graphical event loop.
    pub fn send_input(&self, bytes: &[u8]) -> SessionResult<()> {
        if self.closed {
            return Err(SessionError::SessionClosed);
        }
        if bytes.len() > MAX_INPUT_CHUNK_BYTES {
            return Err(SessionError::InputTooLarge {
                actual: bytes.len(),
                maximum: MAX_INPUT_CHUNK_BYTES,
            });
        }
        if bytes.is_empty() {
            return Ok(());
        }
        let Some(input) = self.input.as_ref() else {
            return Err(SessionError::SessionClosed);
        };
        match input.try_send(bytes.to_vec()) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => Err(SessionError::InputQueueFull),
            Err(TrySendError::Disconnected(_)) => Err(SessionError::SessionClosed),
        }
    }

    /// Drain one already-buffered output event without waiting.
    /// Whether the shell side is reading a secret with echo disabled.
    pub fn password_prompt_active(&self) -> bool {
        self.pty.password_prompt_active()
    }

    pub fn try_recv(&self) -> Option<SessionEvent> {
        self.output.try_recv().ok()
    }

    /// Propagate the new character-grid and pixel dimensions to the PTY.
    pub fn resize(&self, size: TerminalSize) -> SessionResult<()> {
        if self.closed {
            return Err(SessionError::SessionClosed);
        }
        self.pty.resize(size)?;
        Ok(())
    }

    /// Apply geometry derived from the renderer's physical surface and cell metrics.
    ///
    /// TIOCSWINSZ updates both character and pixel dimensions and lets the
    /// kernel notify the foreground process group about the new terminal size.
    pub fn resize_to_geometry(&self, geometry: TerminalGeometry) -> SessionResult<()> {
        self.resize(geometry.terminal_size())
    }

    /// Poll the child without blocking the UI thread.
    pub fn try_wait(&mut self) -> SessionResult<Option<ExitStatus>> {
        match self.child.as_mut() {
            Some(child) => {
                let status = child.try_wait().map_err(SessionError::from)?;
                if let Some(status) = status {
                    self.child.take();
                    self.exit_status = Some(status);
                    self.finish_input();
                }
                Ok(status)
            }
            None => Ok(None),
        }
    }

    /// Release the input sender after process exit so the input worker terminates.
    pub fn finish_input(&mut self) {
        self.input.take();
    }

    /// Take a process status observed before the runtime consumed its event.
    pub fn take_exit_status(&mut self) -> Option<ExitStatus> {
        self.exit_status.take()
    }

    /// Request session shutdown without waiting on the graphical event loop.
    ///
    /// A dedicated reaper owns the child after this call and performs bounded
    /// SIGHUP → SIGTERM → SIGKILL escalation before reaping it.
    pub fn close(&mut self) -> SessionResult<()> {
        if self.closed {
            return Ok(());
        }
        self.closed = true;
        self.finish_input();

        let Some(mut child) = self.child.take() else {
            return Ok(());
        };
        match child.try_wait() {
            Ok(Some(status)) => {
                self.exit_status = Some(status);
                return Ok(());
            }
            Ok(None) => {}
            Err(error) => {
                self.child = Some(child);
                self.closed = false;
                return Err(SessionError::Io(error));
            }
        }

        let child_slot = Arc::new(Mutex::new(Some(child)));
        let worker_slot = Arc::clone(&child_slot);
        let exit_tx = self.output_tx.clone();

        let worker = thread::Builder::new()
            .name("aurea-terminal-reaper".into())
            .spawn(move || {
                let Some(mut child) = worker_slot.lock().ok().and_then(|mut slot| slot.take())
                else {
                    return;
                };
                reap_child(&mut child, &exit_tx);
            });

        if let Err(error) = worker {
            if let Ok(mut slot) = child_slot.lock() {
                self.child = slot.take();
            }
            self.closed = false;
            return Err(SessionError::Io(error));
        }

        Ok(())
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

fn reap_child(child: &mut Child, events: &SyncSender<SessionEvent>) {
    let process_group = -(child.id() as libc::pid_t);
    let _ = unsafe { libc::kill(process_group, libc::SIGHUP) };

    for _ in 0..20 {
        match child.try_wait() {
            Ok(Some(status)) => {
                let _ = events.send(SessionEvent::Exited(status));
                return;
            }
            Ok(None) => thread::sleep(Duration::from_millis(25)),
            Err(_) => break,
        }
    }

    let _ = unsafe { libc::kill(process_group, libc::SIGTERM) };
    for _ in 0..10 {
        match child.try_wait() {
            Ok(Some(status)) => {
                let _ = events.send(SessionEvent::Exited(status));
                return;
            }
            Ok(None) => thread::sleep(Duration::from_millis(25)),
            Err(_) => break,
        }
    }

    let _ = unsafe { libc::kill(process_group, libc::SIGKILL) };
    if let Ok(status) = child.wait() {
        let _ = events.send(SessionEvent::Exited(status));
    }
}

fn is_executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.is_absolute()
        && std::fs::metadata(path)
            .map(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
}

/// Read fixed-size chunks away from the UI thread. `SyncSender::send` is
/// intentionally allowed to wait when the bounded queue is full; the child
/// then experiences normal PTY backpressure until the runtime drains events.
fn spawn_output_worker(mut reader: File, output: SyncSender<SessionEvent>) -> io::Result<()> {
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
                        if output
                            .send(SessionEvent::Output(buffer[..length].to_vec()))
                            .is_err()
                        {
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
                        let _ = output.send(SessionEvent::OutputClosed);
                        break;
                    }
                }
            }
        })
        .map(|_| ())
}

fn spawn_input_worker(
    mut writer: File,
    input: Receiver<Vec<u8>>,
    events: SyncSender<SessionEvent>,
) -> io::Result<()> {
    thread::Builder::new()
        .name("aurea-terminal-input".into())
        .spawn(move || {
            while let Ok(bytes) = input.recv() {
                if let Err(error) = writer.write_all(&bytes) {
                    if error.raw_os_error() == Some(libc::EIO) {
                        break;
                    }
                    let _ = events.send(SessionEvent::InputError(error.to_string()));
                    break;
                }
            }
        })
        .map(|_| ())
}

fn terminate_spawned_child(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}
