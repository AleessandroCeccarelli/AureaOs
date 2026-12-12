// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — ClamD Unix descriptor client
// Copyright (C) 2026 Alessandro Ceccarelli

//! One-request-per-connection ClamD client using Unix FILDES/SCM_RIGHTS.
//!
//! The caller must pass a read-only descriptor obtained from the trusted
//! broker's object resolver. This adapter never accepts a path.

use std::{
    io::{self, IoSlice, Read, Write},
    os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd},
    os::unix::net::UnixStream,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use aurea_desktop_api::security::{
    ScanIncompleteReason, ScanObjectHandle, ScanRequest, ScanResult, ScanVerdict,
};
use nix::{
    fcntl::{FcntlArg, OFlag, fcntl},
    sys::{
        socket::{ControlMessage, MsgFlags, getsockopt, sendmsg, sockopt::PeerCredentials},
        stat::{SFlag, fstat},
    },
};

const CLAMD_SOCKET_PATH: &str = "/run/aurea-shield/clamd.sock";
const PING_COMMAND: &[u8] = b"zPING\0";

use super::protocol::{
    ClamdProtocolError, FILDES_COMMAND, MAX_REPLY_BYTES, VERSION_COMMANDS_COMMAND,
    parse_scan_reply, supports_fildes,
};

/// Private ClamD transport failure. A transport error is never a clean verdict.
#[derive(Debug)]
pub enum ClamdClientError {
    Io(io::Error),
    Resolver(io::Error),
    Ancillary(nix::errno::Errno),
    Metadata(nix::errno::Errno),
    Protocol(ClamdProtocolError),
    DescriptorNotSent,
    InvalidDescriptorAccess,
    Cancelled,
    DeadlineExceeded,
}

impl std::fmt::Display for ClamdClientError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "ClamD I/O failure: {error}"),
            Self::Resolver(error) => write!(formatter, "scan object resolution failed: {error}"),
            Self::Ancillary(error) => {
                write!(formatter, "ClamD descriptor transfer failed: {error}")
            }
            Self::Metadata(error) => {
                write!(formatter, "scan descriptor metadata unavailable: {error}")
            }
            Self::Protocol(error) => write!(formatter, "ClamD protocol failure: {error:?}"),
            Self::DescriptorNotSent => {
                formatter.write_str("ClamD did not accept the descriptor message")
            }
            Self::InvalidDescriptorAccess => formatter
                .write_str("scan object resolver returned a descriptor that is not readable"),
            Self::Cancelled => formatter.write_str("scan request was cancelled"),
            Self::DeadlineExceeded => {
                formatter.write_str("scan request exceeded its wall-clock budget")
            }
        }
    }
}

impl std::error::Error for ClamdClientError {}

impl From<io::Error> for ClamdClientError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Kernel-authenticated identity of the peer on the trusted local IPC channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanPeerIdentity {
    pid: i32,
    uid: u32,
    gid: u32,
}

impl ScanPeerIdentity {
    /// Reads immutable peer credentials from the accepted Unix IPC connection.
    pub fn from_unix_stream(stream: &UnixStream) -> io::Result<Self> {
        let credentials = getsockopt(stream, PeerCredentials)
            .map_err(|error| io::Error::from_raw_os_error(error as i32))?;
        Ok(Self {
            pid: credentials.pid(),
            uid: credentials.uid(),
            gid: credentials.gid(),
        })
    }

    pub const fn pid(self) -> i32 {
        self.pid
    }

    pub const fn uid(self) -> u32 {
        self.uid
    }

    pub const fn gid(self) -> u32 {
        self.gid
    }
}

/// Trusted broker boundary that resolves an opaque handle to a read-only FD.
///
/// Implementations must enforce caller authorization and object access policy;
/// handles are bound to the exact authenticated peer identity.
pub trait ScanObjectResolver: Send + Sync {
    fn resolve_readonly(
        &self,
        object: ScanObjectHandle,
        peer: ScanPeerIdentity,
    ) -> io::Result<OwnedFd>;
}

/// ClamD client bound to one local Unix socket.
#[derive(Debug, Clone, Copy, Default)]
pub struct ClamdClient;

impl ClamdClient {
    pub fn new() -> Self {
        Self
    }

    /// Verifies that the local daemon answers the ClamD protocol health probe.
    pub fn ping(&self) -> Result<(), ClamdClientError> {
        let mut stream = UnixStream::connect(CLAMD_SOCKET_PATH)?;
        let timeout = Duration::from_secs(2);
        stream.set_read_timeout(Some(timeout))?;
        stream.set_write_timeout(Some(timeout))?;
        stream.write_all(PING_COMMAND)?;

        let mut reply = Vec::with_capacity(8);
        let mut byte = [0_u8; 1];
        loop {
            match stream.read(&mut byte) {
                Ok(0) => {
                    return Err(ClamdClientError::Protocol(
                        ClamdProtocolError::MissingTerminator,
                    ));
                }
                Ok(_) if byte[0] == 0 => break,
                Ok(_) => {
                    if reply.len() >= 16 {
                        return Err(ClamdClientError::Protocol(
                            ClamdProtocolError::ReplyTooLarge,
                        ));
                    }
                    reply.push(byte[0]);
                }
                Err(error) => return Err(ClamdClientError::Io(error)),
            }
        }

        if reply == b"PONG" {
            Ok(())
        } else {
            Err(ClamdClientError::Protocol(
                ClamdProtocolError::UnexpectedReply,
            ))
        }
    }

    /// Resolves the request's opaque object handle and scans its read-only FD.
    ///
    /// FILDES is mandatory. The client probes VERSIONCOMMANDS on every
    /// connection and refuses path-based fallback if descriptor passing is
    /// unavailable. The daemon response is correlated to the request ID.
    pub fn scan(
        &self,
        request: &ScanRequest,
        peer: ScanPeerIdentity,
        resolver: &dyn ScanObjectResolver,
    ) -> Result<ScanResult, ClamdClientError> {
        self.scan_cancellable(request, peer, resolver, &AtomicBool::new(false))
    }

    pub fn scan_cancellable(
        &self,
        request: &ScanRequest,
        peer: ScanPeerIdentity,
        resolver: &dyn ScanObjectResolver,
        cancelled: &AtomicBool,
    ) -> Result<ScanResult, ClamdClientError> {
        let deadline =
            Instant::now() + Duration::from_millis(request.budget().wall_time_limit_ms());
        if cancelled.load(Ordering::Acquire) {
            return Ok(incomplete_result(request, ScanIncompleteReason::Cancelled));
        }
        let file = resolver
            .resolve_readonly(request.object(), peer)
            .map_err(ClamdClientError::Resolver)?;
        self.scan_fd(request, file.as_fd(), cancelled, deadline)
    }

    fn scan_fd(
        &self,
        request: &ScanRequest,
        file: BorrowedFd<'_>,
        cancelled: &AtomicBool,
        deadline: Instant,
    ) -> Result<ScanResult, ClamdClientError> {
        let access_flags = fcntl(file, FcntlArg::F_GETFL).map_err(ClamdClientError::Metadata)?;
        if access_flags & 0b11 != 0 {
            return Err(ClamdClientError::InvalidDescriptorAccess);
        }
        if OFlag::from_bits_truncate(access_flags).contains(OFlag::O_PATH) {
            return Err(ClamdClientError::InvalidDescriptorAccess);
        }

        let metadata = fstat(file).map_err(ClamdClientError::Metadata)?;
        if !SFlag::from_bits_truncate(metadata.st_mode).contains(SFlag::S_IFREG) {
            return Ok(ScanResult::new(
                request.request_id(),
                ScanVerdict::Incomplete {
                    reason: ScanIncompleteReason::UnsupportedFormat,
                },
            ));
        }
        if metadata.st_size < 0
            || metadata.st_size as u64 > request.budget().file_size_limit_bytes()
        {
            return Ok(ScanResult::new(
                request.request_id(),
                ScanVerdict::Incomplete {
                    reason: ScanIncompleteReason::FileTooLarge,
                },
            ));
        }
        let initial_identity = (
            metadata.st_dev,
            metadata.st_ino,
            metadata.st_size,
            metadata.st_mtime,
            metadata.st_mtime_nsec,
            metadata.st_ctime,
            metadata.st_ctime_nsec,
        );

        if cancelled.load(Ordering::Acquire) {
            return Ok(incomplete_result(request, ScanIncompleteReason::Cancelled));
        }
        if Instant::now() >= deadline {
            return Ok(incomplete_result(
                request,
                ScanIncompleteReason::BudgetExceeded,
            ));
        }
        let mut stream = UnixStream::connect(CLAMD_SOCKET_PATH)?;
        stream.set_write_timeout(Some(Duration::from_millis(100)))?;

        stream.write_all(VERSION_COMMANDS_COMMAND)?;
        let capabilities = match read_reply(&mut stream, cancelled, deadline) {
            Ok(reply) => reply,
            Err(ClamdClientError::Cancelled) => {
                return Ok(incomplete_result(request, ScanIncompleteReason::Cancelled));
            }
            Err(ClamdClientError::DeadlineExceeded) => {
                return Ok(incomplete_result(
                    request,
                    ScanIncompleteReason::BudgetExceeded,
                ));
            }
            Err(error) => return Err(error),
        };
        if !supports_fildes(&capabilities) {
            return Err(ClamdClientError::Protocol(
                ClamdProtocolError::UnexpectedReply,
            ));
        }

        stream.write_all(FILDES_COMMAND)?;
        let descriptors = [file.as_raw_fd()];
        let ancillary = [ControlMessage::ScmRights(&descriptors)];
        let payload = [IoSlice::new(b"x")];
        let sent = sendmsg::<()>(
            stream.as_raw_fd(),
            &payload,
            &ancillary,
            MsgFlags::empty(),
            None,
        )
        .map_err(ClamdClientError::Ancillary)?;
        if sent != 1 {
            return Err(ClamdClientError::DescriptorNotSent);
        }

        let verdict = match read_reply(&mut stream, cancelled, deadline) {
            Ok(reply) => parse_scan_reply(&reply).map_err(ClamdClientError::Protocol)?,
            Err(ClamdClientError::Cancelled) => ScanVerdict::Incomplete {
                reason: ScanIncompleteReason::Cancelled,
            },
            Err(ClamdClientError::DeadlineExceeded) => ScanVerdict::Incomplete {
                reason: ScanIncompleteReason::BudgetExceeded,
            },
            Err(error) => return Err(error),
        };

        // A descriptor pins the inode, but another writer may still mutate
        // its contents while ClamD is reading it. Never report a clean result
        // if the file metadata changed across the scan window.
        let final_metadata = fstat(file).map_err(ClamdClientError::Metadata)?;
        let final_identity = (
            final_metadata.st_dev,
            final_metadata.st_ino,
            final_metadata.st_size,
            final_metadata.st_mtime,
            final_metadata.st_mtime_nsec,
            final_metadata.st_ctime,
            final_metadata.st_ctime_nsec,
        );
        if final_identity != initial_identity {
            return Ok(incomplete_result(
                request,
                ScanIncompleteReason::ObjectChangedDuringScan,
            ));
        }

        Ok(ScanResult::new(request.request_id(), verdict))
    }
}

fn read_reply(
    stream: &mut UnixStream,
    cancelled: &AtomicBool,
    deadline: Instant,
) -> Result<Vec<u8>, ClamdClientError> {
    let mut reply = Vec::with_capacity(128);
    let mut byte = [0_u8; 1];

    loop {
        if cancelled.load(Ordering::Acquire) {
            return Err(ClamdClientError::Cancelled);
        }
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .ok_or(ClamdClientError::DeadlineExceeded)?;
        stream.set_read_timeout(Some(remaining.min(Duration::from_millis(100))))?;

        match stream.read(&mut byte) {
            Ok(0) => {
                return Err(ClamdClientError::Protocol(
                    ClamdProtocolError::MissingTerminator,
                ));
            }
            Ok(_) if byte[0] == 0 => return Ok(reply),
            Ok(_) => {
                if reply.len() >= MAX_REPLY_BYTES {
                    return Err(ClamdClientError::Protocol(
                        ClamdProtocolError::ReplyTooLarge,
                    ));
                }
                reply.push(byte[0]);
            }
            Err(error)
                if error.kind() == io::ErrorKind::TimedOut
                    || error.kind() == io::ErrorKind::WouldBlock =>
            {
                continue;
            }
            Err(error) => return Err(ClamdClientError::Io(error)),
        }
    }
}

fn incomplete_result(request: &ScanRequest, reason: ScanIncompleteReason) -> ScanResult {
    ScanResult::new(request.request_id(), ScanVerdict::Incomplete { reason })
}
