// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard authenticated Unix transport
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-session Unix socket boundary for application Clipboard operations.
//!
//! The accepted socket is the sole source of peer credentials. Request payloads
//! never carry process, user, group, session or application identity.

use std::{
    collections::HashMap,
    fs,
    io::{self, Read, Write},
    os::unix::{
        fs::{FileTypeExt, MetadataExt},
        net::{UnixListener, UnixStream},
        prelude::PermissionsExt,
    },
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};

use nix::sys::socket::{getsockopt, sockopt::PeerCredentials};

use aurea_desktop_api::{
    application::{AuthenticatedUnixCallerResolver, PermissionBroker, UnixPeerCredentials},
    clipboard::{
        ApplicationClipboard, CLIPBOARD_TRANSFER_IDLE_TIMEOUT, ClipboardReadStream,
        ClipboardTransferEvent,
    },
};

use crate::{AuthorizedApplicationClipboard, ClipboardService};

use super::{
    CLIPBOARD_HEADER_BYTES, CLIPBOARD_MAX_FRAME_BYTES, ClipboardIpcRequest, decode_header,
    decode_request,
};

const MAX_CONNECTIONS: usize = 32;
// A staged application source may legitimately wait for the full Clipboard
// idle window before producing its next chunk. Keep the socket deadline slightly
// longer so the protocol timeout, rather than a shorter transport timeout, wins.
const SOCKET_READ_TIMEOUT: Duration = Duration::from_secs(35);
const SOCKET_WRITE_TIMEOUT: Duration = Duration::from_secs(10);
const ACCEPT_POLL_INTERVAL: Duration = Duration::from_millis(25);
const SHUTDOWN_DRAIN_TIMEOUT: Duration = Duration::from_secs(10);
const RESPONSE_OK: u8 = 0;
const RESPONSE_REJECTED: u8 = 1;
const RESPONSE_FAILED: u8 = 2;
const RESPONSE_PERMISSION_REQUIRED: u8 = 5;

/// Authenticated operation dispatcher. Implementations receive only the
/// capability-checked facade; they never receive raw provider state.
pub trait ClipboardIpcRequestHandler: Send + Sync {
    fn handle(
        &self,
        connection_id: u64,
        clipboard: &dyn ApplicationClipboard,
        request: ClipboardIpcRequest,
    ) -> Result<ClipboardIpcResponse, ClipboardIpcHandlerError>;

    /// Drops every transfer owned by a disconnected authenticated peer.
    fn disconnect(&self, _connection_id: u64) {}
}

pub enum ClipboardIpcResponse {
    Payload(Vec<u8>),
    Stream(ClipboardReadStream),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardIpcHandlerError {
    Rejected,
    PermissionRequired,
    Unavailable,
    Failed,
}

/// Trusted per-user Clipboard IPC listener.
pub struct ClipboardIpcServer {
    listener: UnixListener,
    socket_path: PathBuf,
    service: Arc<ClipboardService>,
    resolver: Arc<AuthenticatedUnixCallerResolver>,
    permissions: Arc<dyn PermissionBroker>,
    handler: Arc<dyn ClipboardIpcRequestHandler>,
    active_connections: Arc<AtomicUsize>,
    active_streams: Arc<Mutex<HashMap<u64, UnixStream>>>,
    next_connection_id: AtomicU64,
    socket_device: u64,
    socket_inode: u64,
}

impl ClipboardIpcServer {
    /// Binds beneath a private runtime directory owned by the service user.
    /// The directory must be owned by the effective UID and have mode 0700.
    pub fn bind(
        path: impl AsRef<Path>,
        service: Arc<ClipboardService>,
        resolver: Arc<AuthenticatedUnixCallerResolver>,
        permissions: Arc<dyn PermissionBroker>,
        handler: Arc<dyn ClipboardIpcRequestHandler>,
    ) -> io::Result<Self> {
        let path = path.as_ref();
        let parent = path.parent().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "Clipboard socket requires a parent directory",
            )
        })?;
        let metadata = fs::symlink_metadata(parent)?;
        let mode = metadata.mode() & 0o777;
        if !metadata.file_type().is_dir()
            || metadata.uid() != nix::unistd::geteuid().as_raw()
            || mode & 0o077 != 0
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Clipboard runtime directory must be service-owned and inaccessible to group/other",
            ));
        }
        if fs::symlink_metadata(path).is_ok() {
            return Err(io::Error::new(
                io::ErrorKind::AddrInUse,
                "Clipboard socket path already exists; refusing to replace an unknown entry",
            ));
        }

        let listener = UnixListener::bind(path)?;
        if let Err(error) = fs::set_permissions(path, fs::Permissions::from_mode(0o600)) {
            drop(listener);
            let _ = fs::remove_file(path);
            return Err(error);
        }
        let socket_metadata = fs::symlink_metadata(path)?;
        if !socket_metadata.file_type().is_socket() {
            drop(listener);
            let _ = fs::remove_file(path);
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Clipboard listener path is not a Unix socket",
            ));
        }
        let socket_device = socket_metadata.dev();
        let socket_inode = socket_metadata.ino();
        listener.set_nonblocking(true)?;

        Ok(Self {
            listener,
            socket_path: path.to_path_buf(),
            service,
            resolver,
            permissions,
            handler,
            active_connections: Arc::new(AtomicUsize::new(0)),
            active_streams: Arc::new(Mutex::new(HashMap::new())),
            next_connection_id: AtomicU64::new(1),
            socket_device,
            socket_inode,
        })
    }

    /// Accepts authenticated clients until shutdown is requested.
    pub fn serve_until(&self, shutdown: &AtomicBool) -> io::Result<()> {
        let serve_result = loop {
            if shutdown.load(Ordering::Acquire) {
                break Ok(());
            }

            match self.listener.accept() {
                Ok((stream, _)) => {
                    let active = self.active_connections.fetch_add(1, Ordering::AcqRel);
                    if active >= MAX_CONNECTIONS {
                        self.active_connections.fetch_sub(1, Ordering::AcqRel);
                        drop(stream);
                        continue;
                    }
                    let connection_id = match self.next_connection_id.try_update(
                        Ordering::AcqRel,
                        Ordering::Acquire,
                        |current| current.checked_add(1),
                    ) {
                        Ok(id) if id != 0 => id,
                        _ => {
                            drop(stream);
                            self.active_connections.fetch_sub(1, Ordering::AcqRel);
                            continue;
                        }
                    };
                    let control_stream = match stream.try_clone() {
                        Ok(stream) => stream,
                        Err(error) => {
                            drop(stream);
                            self.active_connections.fetch_sub(1, Ordering::AcqRel);
                            break Err(error);
                        }
                    };
                    self.active_streams
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .insert(connection_id, control_stream);
                    let active_streams = Arc::clone(&self.active_streams);
                    let service = Arc::clone(&self.service);
                    let resolver = Arc::clone(&self.resolver);
                    let permissions = Arc::clone(&self.permissions);
                    let handler = Arc::clone(&self.handler);
                    let active_connections = Arc::clone(&self.active_connections);

                    if let Err(error) = thread::Builder::new()
                        .name("aurea-clipboard-ipc".to_owned())
                        .spawn(move || {
                            let _guard = ActiveConnectionGuard {
                                active_connections,
                                active_streams,
                                connection_id,
                            };
                            let _ = serve_connection(
                                stream,
                                connection_id,
                                service,
                                resolver,
                                permissions,
                                handler,
                            );
                        })
                    {
                        self.active_streams
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .remove(&connection_id);
                        self.active_connections.fetch_sub(1, Ordering::AcqRel);
                        break Err(error);
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(ACCEPT_POLL_INTERVAL);
                }
                Err(error) => break Err(error),
            }
        };

        // Every exit path, including listener and thread-spawn failures, is a
        // cancellation boundary for peers already accepted by this server.
        self.interrupt_active_connections();
        let drain_result = self.wait_for_active_connections();

        serve_result.and(drain_result)
    }

    fn interrupt_active_connections(&self) {
        let streams = self
            .active_streams
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for stream in streams.values() {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
    }

    fn wait_for_active_connections(&self) -> io::Result<()> {
        let deadline = std::time::Instant::now() + SHUTDOWN_DRAIN_TIMEOUT;
        while self.active_connections.load(Ordering::Acquire) != 0 {
            if std::time::Instant::now() >= deadline {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "Clipboard IPC clients did not drain before shutdown deadline",
                ));
            }
            thread::sleep(ACCEPT_POLL_INTERVAL);
        }
        Ok(())
    }
}

impl Drop for ClipboardIpcServer {
    fn drop(&mut self) {
        // A dropped server must not leave detached peer workers blocked on
        // sockets whose listener is no longer being serviced.
        self.interrupt_active_connections();

        // Never unlink a path that no longer names the socket created by this
        // server. The private runtime directory prevents untrusted peers from
        // racing this check with a replacement.
        let _ = remove_owned_socket(&self.socket_path, self.socket_device, self.socket_inode);
    }
}

fn remove_owned_socket(path: &Path, device: u64, inode: u64) -> io::Result<()> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };

    if metadata.file_type().is_socket() && metadata.dev() == device && metadata.ino() == inode {
        fs::remove_file(path)?;
    }
    Ok(())
}

struct ActiveConnectionGuard {
    active_connections: Arc<AtomicUsize>,
    active_streams: Arc<Mutex<HashMap<u64, UnixStream>>>,
    connection_id: u64,
}

impl Drop for ActiveConnectionGuard {
    fn drop(&mut self) {
        self.active_streams
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&self.connection_id);
        self.active_connections.fetch_sub(1, Ordering::AcqRel);
    }
}

fn serve_connection(
    mut stream: UnixStream,
    connection_id: u64,
    service: Arc<ClipboardService>,
    resolver: Arc<AuthenticatedUnixCallerResolver>,
    permissions: Arc<dyn PermissionBroker>,
    handler: Arc<dyn ClipboardIpcRequestHandler>,
) -> io::Result<()> {
    stream.set_read_timeout(Some(SOCKET_READ_TIMEOUT))?;
    stream.set_write_timeout(Some(SOCKET_WRITE_TIMEOUT))?;

    let _handler_guard = HandlerConnectionGuard {
        handler: Arc::clone(&handler),
        connection_id,
    };
    let peer = peer_credentials(&stream)?;
    let clipboard = AuthorizedApplicationClipboard::register_authenticated_unix_peer(
        service,
        resolver.as_ref(),
        peer,
        permissions,
    )
    .map_err(|_| {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Clipboard peer authorization failed",
        )
    })?;

    loop {
        // Bound the complete frame, not each individual read. SO_RCVTIMEO alone
        // is an inactivity timeout and permits a peer to drip bytes forever.
        let frame_deadline = std::time::Instant::now() + SOCKET_READ_TIMEOUT;
        let mut header = [0_u8; CLIPBOARD_HEADER_BYTES];
        match read_exact_before(&mut stream, &mut header, frame_deadline) {
            Ok(()) => {}
            Err(error)
                if error.kind() == io::ErrorKind::UnexpectedEof
                    || error.kind() == io::ErrorKind::ConnectionReset =>
            {
                return Ok(());
            }
            Err(error) => return Err(error),
        }

        let decoded = match decode_header(&header) {
            Ok(decoded) => decoded,
            Err(_error) => {
                // A rejected header leaves the stream boundary untrustworthy:
                // close rather than attempting to resynchronize on attacker data.
                write_response(&mut stream, RESPONSE_REJECTED, &[])?;
                return Ok(());
            }
        };

        let mut payload = vec![0_u8; decoded.payload_len];
        read_exact_before(&mut stream, &mut payload, frame_deadline)?;
        let request = match decode_request(decoded.operation, &payload) {
            Ok(request) => request,
            Err(_) => {
                write_response(&mut stream, RESPONSE_REJECTED, &[])?;
                continue;
            }
        };

        match handler.handle(connection_id, &clipboard, request) {
            Ok(ClipboardIpcResponse::Payload(response))
                if response.len() <= CLIPBOARD_MAX_FRAME_BYTES =>
            {
                write_response(&mut stream, RESPONSE_OK, &response)?;
            }
            Ok(ClipboardIpcResponse::Payload(_)) => {
                write_response(&mut stream, RESPONSE_FAILED, &[])?
            }
            Ok(ClipboardIpcResponse::Stream(read_stream)) => {
                stream_clipboard_response(&mut stream, read_stream)?;
            }
            Err(ClipboardIpcHandlerError::Rejected) => {
                write_response(&mut stream, RESPONSE_REJECTED, &[])?;
            }
            Err(ClipboardIpcHandlerError::PermissionRequired) => {
                write_response(&mut stream, RESPONSE_PERMISSION_REQUIRED, &[])?;
            }
            Err(ClipboardIpcHandlerError::Unavailable) => {
                write_response(&mut stream, RESPONSE_FAILED, &[])?;
            }
            Err(ClipboardIpcHandlerError::Failed) => {
                write_response(&mut stream, RESPONSE_FAILED, &[])?;
            }
        }
    }
}

/// Reads one complete IPC frame section before its shared absolute deadline.
fn read_exact_before(
    stream: &mut UnixStream,
    buffer: &mut [u8],
    deadline: std::time::Instant,
) -> io::Result<()> {
    let mut offset = 0;
    while offset < buffer.len() {
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        if remaining.is_zero() {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "Clipboard IPC frame deadline elapsed",
            ));
        }
        stream.set_read_timeout(Some(remaining))?;
        match stream.read(&mut buffer[offset..]) {
            Ok(0) => {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "Clipboard IPC frame ended before its declared length",
                ));
            }
            Ok(read) => offset += read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error)
                if error.kind() == io::ErrorKind::WouldBlock
                    || error.kind() == io::ErrorKind::TimedOut =>
            {
                if std::time::Instant::now() >= deadline {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "Clipboard IPC frame deadline elapsed",
                    ));
                }
            }
            Err(error) => return Err(error),
        }
    }
    stream.set_read_timeout(Some(SOCKET_READ_TIMEOUT))?;
    Ok(())
}

fn peer_credentials(stream: &UnixStream) -> io::Result<UnixPeerCredentials> {
    let credentials = getsockopt(stream, PeerCredentials)
        .map_err(|error| io::Error::from_raw_os_error(error as i32))?;
    let pid = u32::try_from(credentials.pid()).map_err(|_| {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            "invalid Clipboard peer PID",
        )
    })?;
    if pid == 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "PID zero is not a valid peer",
        ));
    }

    let (process_start_time, effective_uid, effective_gid) = read_process_identity(pid)?;
    if effective_uid != credentials.uid() || effective_gid != credentials.gid() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "SO_PEERCRED does not match the stable procfs process identity",
        ));
    }

    Ok(UnixPeerCredentials {
        process_id: pid,
        user_id: credentials.uid(),
        group_id: credentials.gid(),
        process_start_time,
    })
}

fn read_process_identity(pid: u32) -> io::Result<(u64, u32, u32)> {
    let base = PathBuf::from("/proc").join(pid.to_string());
    let stat_path = base.join("stat");
    let status_path = base.join("status");
    let initial = read_process_start_time(&stat_path)?;
    let status = fs::read_to_string(status_path)?;
    if status.len() > 16 * 1024 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "proc status exceeds limit",
        ));
    }
    let mut uid = None;
    let mut gid = None;
    for line in status.lines() {
        if let Some(value) = line.strip_prefix("Uid:") {
            uid = parse_effective_id(value);
        } else if let Some(value) = line.strip_prefix("Gid:") {
            gid = parse_effective_id(value);
        }
    }
    let final_start = read_process_start_time(&stat_path)?;
    if initial != final_start {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "peer process changed during credential lookup",
        ));
    }
    Ok((
        initial,
        uid.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "proc UID unavailable"))?,
        gid.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "proc GID unavailable"))?,
    ))
}

fn read_process_start_time(path: &Path) -> io::Result<u64> {
    let stat = fs::read_to_string(path)?;
    if stat.len() > 4 * 1024 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "proc stat exceeds limit",
        ));
    }
    let closing = stat
        .rfind(')')
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "malformed proc stat"))?;
    let start = stat[closing + 1..]
        .split_whitespace()
        .nth(19)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "proc start time unavailable"))?
        .parse::<u64>()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid proc start time"))?;
    if start == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "zero proc start time",
        ));
    }
    Ok(start)
}

fn parse_effective_id(value: &str) -> Option<u32> {
    value.split_whitespace().nth(1)?.parse().ok()
}

fn write_response(stream: &mut UnixStream, status: u8, payload: &[u8]) -> io::Result<()> {
    let length = u32::try_from(payload.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Clipboard response too large"))?;
    // Share one absolute deadline across status, length and payload. A peer
    // must not keep a connection worker alive by slowly draining each write.
    let deadline = std::time::Instant::now() + SOCKET_WRITE_TIMEOUT;
    write_all_before(stream, &[status], deadline)?;
    write_all_before(stream, &length.to_be_bytes(), deadline)?;
    write_all_before(stream, payload, deadline)
}

/// Writes one complete response section before its shared absolute deadline.
fn write_all_before(
    stream: &mut UnixStream,
    buffer: &[u8],
    deadline: std::time::Instant,
) -> io::Result<()> {
    let mut offset = 0;
    while offset < buffer.len() {
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        if remaining.is_zero() {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "Clipboard IPC response deadline elapsed",
            ));
        }
        stream.set_write_timeout(Some(remaining))?;
        match stream.write(&buffer[offset..]) {
            Ok(0) => {
                return Err(io::Error::new(
                    io::ErrorKind::WriteZero,
                    "Clipboard IPC response write made no progress",
                ));
            }
            Ok(written) => offset += written,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error)
                if error.kind() == io::ErrorKind::WouldBlock
                    || error.kind() == io::ErrorKind::TimedOut =>
            {
                if std::time::Instant::now() >= deadline {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "Clipboard IPC response deadline elapsed",
                    ));
                }
            }
            Err(error) => return Err(error),
        }
    }
    stream.set_write_timeout(Some(SOCKET_WRITE_TIMEOUT))?;
    Ok(())
}

struct HandlerConnectionGuard {
    handler: Arc<dyn ClipboardIpcRequestHandler>,
    connection_id: u64,
}

impl Drop for HandlerConnectionGuard {
    fn drop(&mut self) {
        self.handler.disconnect(self.connection_id);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ipc_server_socket_cleanup_tests.rs"]
mod socket_cleanup_tests;

const RESPONSE_STREAM_CHUNK: u8 = 3;
const RESPONSE_STREAM_FINISHED: u8 = 4;

fn stream_clipboard_response(
    stream: &mut UnixStream,
    read_stream: ClipboardReadStream,
) -> io::Result<()> {
    let mut last_progress = std::time::Instant::now();
    loop {
        match read_stream.recv_timeout(Duration::from_millis(100)) {
            Ok(ClipboardTransferEvent::Chunk(bytes)) => {
                if bytes.is_empty()
                    || bytes.len() > aurea_desktop_api::clipboard::MAX_CLIPBOARD_CHUNK_BYTES
                {
                    write_response(stream, RESPONSE_FAILED, &[])?;
                    return Ok(());
                }
                write_response(stream, RESPONSE_STREAM_CHUNK, &bytes)?;
                last_progress = std::time::Instant::now();
            }
            Ok(ClipboardTransferEvent::Finished) => {
                write_response(stream, RESPONSE_STREAM_FINISHED, &[])?;
                return Ok(());
            }
            Ok(ClipboardTransferEvent::Failed(_)) => {
                write_response(stream, RESPONSE_FAILED, &[])?;
                return Ok(());
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if last_progress.elapsed() >= CLIPBOARD_TRANSFER_IDLE_TIMEOUT {
                    write_response(stream, RESPONSE_FAILED, &[])?;
                    return Ok(());
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                write_response(stream, RESPONSE_FAILED, &[])?;
                return Ok(());
            }
        }
    }
}
