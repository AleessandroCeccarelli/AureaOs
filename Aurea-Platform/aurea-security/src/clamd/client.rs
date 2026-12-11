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
    time::Duration,
};

use aurea_desktop_api::security::{
    ScanIncompleteReason, ScanObjectHandle, ScanRequest, ScanResult, ScanVerdict,
};
use nix::{
    fcntl::{FcntlArg, fcntl},
    sys::{
        socket::{ControlMessage, MsgFlags, sendmsg},
        stat::{SFlag, fstat},
    },
};

const CLAMD_SOCKET_PATH: &str = "/run/aurea-shield/clamd.sock";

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
    WritableDescriptor,
}

impl std::fmt::Display for ClamdClientError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "ClamD I/O failure: {error}"),
            Self::Resolver(error) => write!(formatter, "scan object resolution failed: {error}"),
            Self::Ancillary(error) => write!(formatter, "ClamD descriptor transfer failed: {error}"),
            Self::Metadata(error) => write!(formatter, "scan descriptor metadata unavailable: {error}"),
            Self::Protocol(error) => write!(formatter, "ClamD protocol failure: {error:?}"),
            Self::DescriptorNotSent => formatter.write_str("ClamD did not accept the descriptor message"),
            Self::WritableDescriptor => formatter.write_str("scan object resolver returned a writable descriptor"),
        }
    }
}

impl std::error::Error for ClamdClientError {}

impl From<io::Error> for ClamdClientError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Trusted broker boundary that resolves an opaque handle to a read-only FD.
///
/// Implementations must enforce caller authorization and object access policy;
/// the handle is not a bearer capability and must be scoped to the request.
/// Kernel-authenticated identity of the peer on the trusted local IPC channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanPeerIdentity {
    pid: i32,
    uid: u32,
    gid: u32,
}

impl ScanPeerIdentity {
    /// Constructed only by the trusted IPC adapter after reading kernel peer credentials.
    pub(crate) const fn from_kernel_credentials(pid: i32, uid: u32, gid: u32) -> Self {
        Self { pid, uid, gid }
    }

    pub const fn pid(self) -> i32 { self.pid }
    pub const fn uid(self) -> u32 { self.uid }
    pub const fn gid(self) -> u32 { self.gid }
}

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
        let file = resolver
            .resolve_readonly(request.object(), peer)
            .map_err(ClamdClientError::Resolver)?;
        self.scan_fd(request, file.as_fd())
    }

    fn scan_fd(
        &self,
        request: &ScanRequest,
        file: BorrowedFd<'_>,
    ) -> Result<ScanResult, ClamdClientError> {
        let access_flags = fcntl(file.as_raw_fd(), FcntlArg::F_GETFL)
            .map_err(ClamdClientError::Metadata)?;
        if access_flags & 0b11 != 0 {
            return Err(ClamdClientError::WritableDescriptor);
        }

        let metadata = fstat(file.as_raw_fd()).map_err(ClamdClientError::Metadata)?;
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

        let timeout = Duration::from_millis(request.budget().wall_time_limit_ms());
        let mut stream = UnixStream::connect(CLAMD_SOCKET_PATH)?;
        stream.set_read_timeout(Some(timeout))?;
        stream.set_write_timeout(Some(timeout))?;

        stream.write_all(VERSION_COMMANDS_COMMAND)?;
        let capabilities = read_reply(&mut stream)?;
        if !supports_fildes(&capabilities) {
            return Err(ClamdClientError::Protocol(ClamdProtocolError::UnexpectedReply));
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

        let verdict = match read_reply(&mut stream) {
            Ok(reply) => parse_scan_reply(&reply).map_err(ClamdClientError::Protocol)?,
            Err(ClamdClientError::Io(error))
                if error.kind() == io::ErrorKind::TimedOut
                    || error.kind() == io::ErrorKind::WouldBlock =>
            {
                ScanVerdict::Incomplete {
                    reason: ScanIncompleteReason::BudgetExceeded,
                }
            }
            Err(error) => return Err(error),
        };

        Ok(ScanResult::new(request.request_id(), verdict))
    }
}

fn read_reply(stream: &mut UnixStream) -> Result<Vec<u8>, ClamdClientError> {
    let mut reply = Vec::with_capacity(128);
    let mut byte = [0_u8; 1];

    loop {
        match stream.read(&mut byte) {
            Ok(0) => return Err(ClamdClientError::Protocol(ClamdProtocolError::MissingTerminator)),
            Ok(_) if byte[0] == 0 => return Ok(reply),
            Ok(_) => {
                if reply.len() >= MAX_REPLY_BYTES {
                    return Err(ClamdClientError::Protocol(ClamdProtocolError::ReplyTooLarge));
                }
                reply.push(byte[0]);
            }
            Err(error) => return Err(ClamdClientError::Io(error)),
        }
    }
}
