// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield Unix IPC server
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded Unix-stream server for the private Shield broker.
//!
//! Every accepted connection is authenticated with SO_PEERCRED. Registration
//! requires exactly one SCM_RIGHTS descriptor; client-supplied paths and
//! identity fields are never parsed. The socket is intended to be created
//! inside the broker-owned runtime directory with restrictive permissions.

use std::{
    collections::HashMap,
    io::{self, Read, Write},
    net::Shutdown,
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
        unix::{
            fs::PermissionsExt,
            net::{UnixListener, UnixStream},
        },
    },
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};

use nix::sys::socket::{ControlMessageOwned, MsgFlags, recvmsg};

use aurea_desktop_api::security::{ScanIncompleteReason, ScanObjectHandle, ScanVerdict};

use crate::ScanPeerIdentity;

use super::{
    ShieldScanBroker,
    protocol::{
        BROKER_HEADER_BYTES, BROKER_MAX_PAYLOAD_BYTES, BrokerOperation, decode_header,
        encode_handle_response,
    },
};

const MAX_CONNECTIONS: usize = 32;
const SHUTDOWN_DRAIN_TIMEOUT: Duration = Duration::from_secs(10);
const SOCKET_READ_TIMEOUT: Duration = Duration::from_secs(10);
const SOCKET_WRITE_TIMEOUT: Duration = Duration::from_secs(10);
const DESCRIPTOR_MARKER: u8 = 0xD1;
const RESPONSE_OK: u8 = 0;
const RESPONSE_REJECTED: u8 = 1;
const RESPONSE_FAILED: u8 = 2;

/// Long-running local server. Constructed only by the trusted Shield service.
pub struct ShieldIpcServer {
    listener: UnixListener,
    socket_path: PathBuf,
    broker: Arc<ShieldScanBroker>,
    active_connections: Arc<AtomicUsize>,
    next_connection_id: AtomicUsize,
    active_streams: Arc<Mutex<HashMap<usize, UnixStream>>>,
}

impl ShieldIpcServer {
    /// Binds a private socket. The caller must provide a broker-owned directory
    /// and arrange its owner/group/mode before allowing clients to connect.
    pub fn bind(path: impl AsRef<Path>, broker: Arc<ShieldScanBroker>) -> io::Result<Self> {
        let path = path.as_ref();
        let listener = UnixListener::bind(path)?;
        listener.set_nonblocking(true)?;
        if let Err(error) = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o660)) {
            drop(listener);
            let _ = std::fs::remove_file(path);
            return Err(error);
        }
        Ok(Self {
            listener,
            socket_path: path.to_path_buf(),
            broker,
            active_connections: Arc::new(AtomicUsize::new(0)),
            next_connection_id: AtomicUsize::new(1),
            active_streams: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    /// Accepts clients until the listener is closed or an unrecoverable error occurs.
    /// Excess connections are rejected instead of creating unbounded threads.
    pub fn serve(&self) -> io::Result<()> {
        self.serve_until(&AtomicBool::new(false))
    }

    /// Serves until the trusted service requests shutdown.
    pub fn serve_until(&self, shutdown: &AtomicBool) -> io::Result<()> {
        self.serve_until_with_tick(shutdown, None, || {})
    }

    /// Serves clients while periodically running a trusted maintenance task.
    ///
    /// The callback runs on the accept thread, so it must be bounded and must
    /// not perform UI work. A health callback may close admission independently
    /// of the IPC transport when a scanner dependency becomes unavailable.
    pub fn serve_until_with_tick(
        &self,
        shutdown: &AtomicBool,
        interval: Option<Duration>,
        mut tick: impl FnMut(),
    ) -> io::Result<()> {
        let mut next_tick = interval.map(|period| std::time::Instant::now() + period);
        while !shutdown.load(Ordering::Acquire) {
            if next_tick.is_some_and(|deadline| std::time::Instant::now() >= deadline) {
                tick();
                next_tick = interval.map(|period| std::time::Instant::now() + period);
            }
            match self.listener.accept() {
                Ok((stream, _)) => {
                    let shutdown_stream = match stream.try_clone() {
                        Ok(stream) => stream,
                        Err(error) => {
                            drop(stream);
                            return match self.shutdown_active_connections() {
                                Ok(()) => Err(error),
                                Err(drain_error) => Err(io::Error::other(format!(
                                    "Shield IPC stream clone failed: {error}; active-connection shutdown also failed: {drain_error}"
                                ))),
                            };
                        }
                    };
                    let current = self.active_connections.fetch_add(1, Ordering::AcqRel);
                    if current >= MAX_CONNECTIONS {
                        self.active_connections.fetch_sub(1, Ordering::AcqRel);
                        drop(stream);
                        continue;
                    }
                    let broker = Arc::clone(&self.broker);
                    let active = Arc::clone(&self.active_connections);
                    let streams = Arc::clone(&self.active_streams);
                    let connection_id = self.next_connection_id.fetch_add(1, Ordering::Relaxed);
                    streams
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .insert(connection_id, shutdown_stream);
                    if let Err(error) = thread::Builder::new()
                        .name("aurea-shield-ipc-client".to_owned())
                        .spawn(move || {
                            let _guard = ConnectionGuard {
                                active,
                                streams,
                                connection_id,
                            };
                            let _ = handle_connection(stream, broker);
                        })
                    {
                        self.active_streams
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .remove(&connection_id);
                        self.active_connections.fetch_sub(1, Ordering::AcqRel);
                        return match self.shutdown_active_connections() {
                            Ok(()) => Err(error),
                            Err(drain_error) => Err(io::Error::other(format!(
                                "Shield IPC client worker creation failed: {error}; active-connection shutdown also failed: {drain_error}"
                            ))),
                        };
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(25));
                }
                Err(error) => {
                    return match self.shutdown_active_connections() {
                        Ok(()) => Err(error),
                        Err(drain_error) => Err(io::Error::other(format!(
                            "Shield IPC accept failed: {error}; active-connection shutdown also failed: {drain_error}"
                        ))),
                    };
                }
            }
        }

        self.shutdown_active_connections()
    }

    fn shutdown_active_connections(&self) -> io::Result<()> {
        // Interrupt every active connection so blocked reads and scans can
        // observe shutdown, revoke their session handles and exit.
        {
            let streams = self
                .active_streams
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            for stream in streams.values() {
                let _ = stream.shutdown(Shutdown::Both);
            }
        }

        let deadline = std::time::Instant::now() + SHUTDOWN_DRAIN_TIMEOUT;
        while self.active_connections.load(Ordering::Acquire) != 0 {
            if std::time::Instant::now() >= deadline {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "Shield IPC connections did not stop before the shutdown deadline",
                ));
            }
            thread::sleep(Duration::from_millis(25));
        }
        Ok(())
    }
}

impl Drop for ShieldIpcServer {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.socket_path);
    }
}

struct ConnectionGuard {
    active: Arc<AtomicUsize>,
    streams: Arc<Mutex<HashMap<usize, UnixStream>>>,
    connection_id: usize,
}

impl Drop for ConnectionGuard {
    fn drop(&mut self) {
        self.streams
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&self.connection_id);
        self.active.fetch_sub(1, Ordering::AcqRel);
    }
}

fn handle_connection(stream: UnixStream, broker: Arc<ShieldScanBroker>) -> io::Result<()> {
    stream.set_read_timeout(Some(SOCKET_READ_TIMEOUT))?;
    stream.set_write_timeout(Some(SOCKET_WRITE_TIMEOUT))?;
    let peer = ScanPeerIdentity::from_unix_stream(&stream)?;
    handle_authenticated_connection(stream, broker, peer)
}

fn handle_authenticated_connection(
    mut stream: UnixStream,
    broker: Arc<ShieldScanBroker>,
    peer: ScanPeerIdentity,
) -> io::Result<()> {
    // Track only handles created on this connection. A process may have
    // several concurrent IPC sessions, so process-wide cleanup would revoke
    // another session's active scans.
    let mut session_handles: Vec<[u8; 16]> = Vec::new();
    let result = (|| {
        loop {
            if peer.ensure_alive().is_err() {
                return Ok(());
            }
            let mut header = [0_u8; BROKER_HEADER_BYTES];
            match stream.read_exact(&mut header) {
                Ok(()) => {}
                Err(error)
                    if error.kind() == io::ErrorKind::UnexpectedEof
                        || error.kind() == io::ErrorKind::ConnectionReset =>
                {
                    return Ok(());
                }
                Err(error) => return Err(error),
            }

            let (operation, payload_len) = match decode_header(&header) {
                Ok(decoded) => decoded,
                Err(_) => {
                    write_response(&mut stream, RESPONSE_REJECTED, &[])?;
                    return Ok(());
                }
            };
            if payload_len > BROKER_MAX_PAYLOAD_BYTES {
                write_response(&mut stream, RESPONSE_REJECTED, &[])?;
                return Ok(());
            }

            let mut payload = vec![0_u8; payload_len];
            stream.read_exact(&mut payload)?;

            match operation {
                BrokerOperation::RegisterObject => {
                    if payload_len != 0 {
                        write_response(&mut stream, RESPONSE_REJECTED, &[])?;
                        continue;
                    }
                    // Reject unauthorized peers before accepting SCM_RIGHTS data
                    // or allocating an entry in the object registry.
                    if broker.authorize_peer(peer.clone()).is_err() {
                        write_response(&mut stream, RESPONSE_REJECTED, &[])?;
                        return Ok(());
                    }
                    let descriptor = match receive_descriptor(stream.as_raw_fd()) {
                        Ok(descriptor) => descriptor,
                        Err(_) => {
                            write_response(&mut stream, RESPONSE_REJECTED, &[])?;
                            continue;
                        }
                    };
                    match broker.register_object(peer.clone(), descriptor) {
                        Ok(handle) => {
                            session_handles.push(handle);
                            let encoded = encode_handle_response(
                                ScanObjectHandle::new(handle).map_err(|_| {
                                    io::Error::new(
                                        io::ErrorKind::InvalidData,
                                        "invalid broker handle",
                                    )
                                })?,
                            );
                            write_response(&mut stream, RESPONSE_OK, &encoded)?;
                        }
                        Err(_) => write_response(&mut stream, RESPONSE_FAILED, &[])?,
                    }
                }
                BrokerOperation::ScanObject => match broker.submit_scan(peer.clone(), &payload) {
                    Ok(ticket) => {
                        // A nonblocking poll notices EOF or unexpected client
                        // data without consuming bytes or relying on unstable
                        // UnixStream::peek APIs.
                        let scan_result =
                            ticket.wait_with_cancellation_check(|| {
                                peer.ensure_alive().is_ok() && connection_is_idle(&stream)
                            });
                        match scan_result {
                            Ok(result) => {
                                if peer.ensure_alive().is_err() {
                                    return Ok(());
                                }
                                let mut response = Vec::with_capacity(1 + 128);
                                match result.verdict() {
                                    ScanVerdict::Clean => response.push(0),
                                    ScanVerdict::ThreatDetected { signature_id } => {
                                        response.push(1);
                                        let signature = signature_id.as_str().as_bytes();
                                        response.push(signature.len() as u8);
                                        response.extend_from_slice(signature);
                                    }
                                    ScanVerdict::Incomplete { reason } => {
                                        response.push(2);
                                        response.push(match reason {
                                            ScanIncompleteReason::BudgetExceeded => 1,
                                            ScanIncompleteReason::FileTooLarge => 2,
                                            ScanIncompleteReason::UnsupportedFormat => 3,
                                            ScanIncompleteReason::EncryptedOrPasswordProtected => 4,
                                            ScanIncompleteReason::ObjectChangedDuringScan => 5,
                                            ScanIncompleteReason::Cancelled => 6,
                                            ScanIncompleteReason::EngineError => 7,
                                            ScanIncompleteReason::DatabaseUnavailable => 8,
                                            ScanIncompleteReason::DatabaseStale => 9,
                                        });
                                    }
                                }
                                write_response(&mut stream, RESPONSE_OK, &response)?;
                            }
                            Err(_) => write_response(&mut stream, RESPONSE_FAILED, &[])?,
                        }
                    }
                    Err(_) => write_response(&mut stream, RESPONSE_REJECTED, &[])?,
                },
                BrokerOperation::RevokeObject => match broker.revoke_object(peer.clone(), &payload) {
                    Ok(revoked) => {
                        if revoked && payload.len() == 16 {
                            let mut handle = [0_u8; 16];
                            handle.copy_from_slice(&payload[..16]);
                            session_handles.retain(|registered| *registered != handle);
                        }
                        write_response(&mut stream, RESPONSE_OK, &[u8::from(revoked)])?;
                    }
                    Err(_) => write_response(&mut stream, RESPONSE_REJECTED, &[])?,
                },
            }
        }
    })();

    // Reclaim this session's descriptors on EOF, malformed traffic or I/O
    // failure. Other sessions from the same PID remain untouched.
    for handle in session_handles {
        let _ = broker.revoke_object(peer.clone(), &handle);
    }
    result
}

fn connection_is_idle(stream: &UnixStream) -> bool {
    let mut descriptor = nix::libc::pollfd {
        fd: stream.as_raw_fd(),
        events: nix::libc::POLLIN | nix::libc::POLLERR | nix::libc::POLLHUP,
        revents: 0,
    };

    // SAFETY: descriptor points to one initialized pollfd for the duration
    // of the call; poll does not retain the pointer.
    let result = unsafe { nix::libc::poll(&mut descriptor, 1, 0) };
    if result == 0 {
        return true;
    }
    if result < 0 {
        return io::Error::last_os_error().kind() == io::ErrorKind::Interrupted;
    }

    // Readability includes EOF and unexpected client data. Both terminate
    // the in-flight request so its connection-scoped handles are reclaimed.
    descriptor.revents
        & (nix::libc::POLLIN | nix::libc::POLLERR | nix::libc::POLLHUP | nix::libc::POLLNVAL)
        == 0
}

fn receive_descriptor(socket: RawFd) -> io::Result<OwnedFd> {
    let mut marker = [0_u8; 1];
    let mut iov = [io::IoSliceMut::new(&mut marker)];
    let mut control = nix::cmsg_space!([RawFd; 8]);
    let message = recvmsg::<()>(
        socket,
        &mut iov,
        Some(&mut control),
        MsgFlags::MSG_CMSG_CLOEXEC,
    )
    .map_err(errno_to_io)?;

    let truncated =
        message.flags.contains(MsgFlags::MSG_CTRUNC) || message.flags.contains(MsgFlags::MSG_TRUNC);
    let bytes = message.bytes;
    let mut received = Vec::new();
    for control_message in message.cmsgs().map_err(errno_to_io)? {
        if let ControlMessageOwned::ScmRights(descriptors) = control_message {
            received.extend(descriptors);
        }
    }

    let valid_message =
        !truncated && bytes == 1 && marker[0] == DESCRIPTOR_MARKER && received.len() == 1;

    if !valid_message {
        for descriptor in received {
            // SAFETY: recvmsg transferred ownership of each returned descriptor.
            unsafe {
                drop(OwnedFd::from_raw_fd(descriptor));
            }
        }
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "registration requires one valid marker and exactly one descriptor",
        ));
    }

    // SAFETY: the single descriptor was transferred to this process by SCM_RIGHTS.
    Ok(unsafe { OwnedFd::from_raw_fd(received[0]) })
}

fn write_response(stream: &mut UnixStream, status: u8, payload: &[u8]) -> io::Result<()> {
    if payload.len() > u16::MAX as usize {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "response too large",
        ));
    }
    stream.write_all(&[status])?;
    stream.write_all(&(payload.len() as u16).to_be_bytes())?;
    stream.write_all(payload)
}

fn errno_to_io(error: nix::errno::Errno) -> io::Error {
    io::Error::from_raw_os_error(error as i32)
}
