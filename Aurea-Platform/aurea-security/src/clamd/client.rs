// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — ClamD INSTREAM client
// Copyright (C) 2026 Alessandro Ceccarelli

//! One-request-per-connection ClamD client using bounded INSTREAM uploads.
//!
//! The caller passes a read-only descriptor obtained from the trusted broker's
//! object resolver. This adapter never accepts or transmits a filesystem path.

use std::{
    fs::File,
    io::{self, Read, Write},
    os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd},
    os::unix::{fs::FileExt, net::UnixStream},
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    sync::{Arc, atomic::{AtomicBool, Ordering}},
    time::{Duration, Instant},
};

use aurea_desktop_api::security::{
    ScanIncompleteReason, ScanObjectHandle, ScanRequest, ScanResult, ScanVerdict,
};
use nix::{
    fcntl::{FcntlArg, OFlag, fcntl},
    sys::{
        socket::{getsockopt, sockopt::PeerCredentials},
        stat::{SFlag, fstat},
    },
    unistd::dup,
};

use super::protocol::{ClamdProtocolError, INSTREAM_COMMAND, MAX_REPLY_BYTES, parse_scan_reply};
use crate::LinuxProcessIdentityResolver;

const CLAMD_SOCKET_PATH: &str = "/run/clamd.scan/clamd.sock";
const PING_COMMAND: &[u8] = b"zPING\0";
const INSTREAM_CHUNK_BYTES: usize = 64 * 1024;
// Keep this ceiling aligned with Fedora's explicit StreamMaxLength setting.
const MAX_CLAMD_STREAM_BYTES: u64 = 100 * 1024 * 1024;
const IO_POLL_INTERVAL: Duration = Duration::from_millis(100);
const CLAMD_CONNECT_TIMEOUT: Duration = Duration::from_secs(2);

/// Private ClamD transport failure. A transport error is never a clean verdict.
#[derive(Debug)]
pub enum ClamdClientError {
    Io(io::Error),
    Resolver(io::Error),
    Metadata(nix::errno::Errno),
    Protocol(ClamdProtocolError),
    InvalidDescriptorAccess,
    ObjectChangedDuringRead,
    IoBudgetExceeded,
    Cancelled,
    DeadlineExceeded,
}

impl std::fmt::Display for ClamdClientError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "ClamD I/O failure: {error}"),
            Self::Resolver(error) => write!(formatter, "scan object resolution failed: {error}"),
            Self::Metadata(error) => {
                write!(formatter, "scan descriptor metadata unavailable: {error}")
            }
            Self::Protocol(error) => write!(formatter, "ClamD protocol failure: {error:?}"),
            Self::InvalidDescriptorAccess => formatter
                .write_str("scan object resolver returned a descriptor that is not readable"),
            Self::ObjectChangedDuringRead => {
                formatter.write_str("scan object changed while being streamed")
            }
            Self::IoBudgetExceeded => {
                formatter.write_str("scan request exceeded its I/O byte budget")
            }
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
#[derive(Debug, Clone)]
pub struct ScanPeerIdentity {
    pid: i32,
    uid: u32,
    gid: u32,
    process_start_time: u64,
    pidfd: Option<Arc<OwnedFd>>,
}

impl PartialEq for ScanPeerIdentity {
    fn eq(&self, other: &Self) -> bool {
        self.pid == other.pid && self.uid == other.uid && self.gid == other.gid
            && self.process_start_time == other.process_start_time
    }
}
impl Eq for ScanPeerIdentity {}
impl ScanPeerIdentity {
    /// Reads immutable peer credentials from the accepted Unix IPC connection.
    pub fn from_unix_stream(stream: &UnixStream) -> io::Result<Self> {
        // Linux 6.5+ SO_PEERPIDFD binds this descriptor to the exact AF_UNIX
        // peer captured by the kernel. Do not substitute pidfd_open(SO_PEERCRED.pid).
        const SO_PEERPIDFD: libc::c_int = 77;
        let mut raw_pidfd: libc::c_int = -1;
        let mut length = std::mem::size_of::<libc::c_int>() as libc::socklen_t;
        // SAFETY: stream is a connected Unix socket and both output pointers are valid.
        let result = unsafe {
            libc::getsockopt(stream.as_raw_fd(), libc::SOL_SOCKET, SO_PEERPIDFD,
                (&mut raw_pidfd as *mut libc::c_int).cast(), &mut length)
        };
        if result != 0 {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied,
                format!("kernel peer pidfd unavailable: {}", io::Error::last_os_error())));
        }
        if length as usize != std::mem::size_of::<libc::c_int>() || raw_pidfd < 0 {
            if raw_pidfd >= 0 {
                // SAFETY: successful getsockopt transferred ownership of this descriptor.
                unsafe { drop(OwnedFd::from_raw_fd(raw_pidfd)); }
            }
            return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid kernel peer pidfd"));
        }
        // SAFETY: SO_PEERPIDFD returns a newly allocated descriptor owned by this process.
        let pidfd = unsafe { OwnedFd::from_raw_fd(raw_pidfd) };
        let flags = unsafe { libc::fcntl(pidfd.as_raw_fd(), libc::F_GETFD) };
        if flags < 0 || unsafe {
            libc::fcntl(pidfd.as_raw_fd(), libc::F_SETFD, flags | libc::FD_CLOEXEC)
        } < 0 {
            return Err(io::Error::last_os_error());
        }

        let credentials = getsockopt(stream, PeerCredentials)
            .map_err(|error| io::Error::from_raw_os_error(error as i32))?;
        let pid = u32::try_from(credentials.pid()).map_err(|_| {
            io::Error::new(io::ErrorKind::PermissionDenied, "invalid Unix peer PID")
        })?;
        let identity = LinuxProcessIdentityResolver::new()
            .resolve(pid)
            .map_err(|_| {
                io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "Unix peer process identity could not be pinned at connection acceptance",
                )
            })?;
        if identity.uid() != credentials.uid() || identity.gid() != credentials.gid() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Unix peer credentials do not match the accepted process snapshot",
            ));
        }
        let peer = Self {
            pid: credentials.pid(),
            uid: credentials.uid(),
            gid: credentials.gid(),
            process_start_time: identity.process_start_time(),
            pidfd: Some(Arc::new(pidfd)),
        };
        // The procfs snapshot may have raced with peer exit/PID reuse. The
        // kernel-issued pidfd remains authoritative and must still be live.
        peer.ensure_alive()?;
        Ok(peer)
    }
    pub const fn pid(&self) -> i32 {
        self.pid
    }
    pub const fn uid(&self) -> u32 {
        self.uid
    }
    pub const fn gid(&self) -> u32 {
        self.gid
    }
    pub const fn process_start_time(&self) -> u64 {
        self.process_start_time
    }

    /// Rejects requests after the exact accepted peer process has exited.
    pub fn ensure_alive(&self) -> io::Result<()> {
        let Some(pidfd) = self.pidfd.as_ref() else {
            #[cfg(test)]
            { return Ok(()); }
            #[cfg(not(test))]
            { return Err(io::Error::new(io::ErrorKind::PermissionDenied, "peer pidfd missing")); }
        };
        let mut descriptor = libc::pollfd { fd: pidfd.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        loop {
            // SAFETY: descriptor points to one initialized pollfd for this call.
            let result = unsafe { libc::poll(&mut descriptor, 1, 0) };
            if result == 0 { return Ok(()); }
            if result < 0 {
                let error = io::Error::last_os_error();
                if error.kind() == io::ErrorKind::Interrupted { continue; }
                return Err(error);
            }
            return Err(io::Error::new(io::ErrorKind::PermissionDenied,
                "authenticated Unix peer process has exited"));
        }
    }

    #[cfg(test)]
    pub(crate) const fn for_test(pid: i32, uid: u32, gid: u32) -> Self {
        Self { pid, uid, gid, process_start_time: 1, pidfd: None }
    }
}

/// Trusted broker boundary that resolves an opaque handle to a read-only FD.
/// Implementations enforce caller authorization; handles bind to the exact peer.
pub trait ScanObjectResolver: Send + Sync {
    fn resolve_readonly(
        &self,
        object: ScanObjectHandle,
        peer: ScanPeerIdentity,
    ) -> io::Result<OwnedFd>;
}

/// ClamD client bound to one local Unix socket.
#[derive(Debug, Clone)]
pub struct ClamdClient {
    socket_path: PathBuf,
}

impl Default for ClamdClient {
    fn default() -> Self {
        Self::new()
    }
}

impl ClamdClient {
    pub fn new() -> Self {
        Self {
            socket_path: PathBuf::from(CLAMD_SOCKET_PATH),
        }
    }
    pub fn with_socket_path(path: impl AsRef<Path>) -> Self {
        Self {
            socket_path: path.as_ref().to_path_buf(),
        }
    }

    /// Verifies that the local daemon answers the ClamD protocol health probe.
    pub fn ping(&self) -> Result<(), ClamdClientError> {
        let mut stream = connect_unix_stream(&self.socket_path, CLAMD_CONNECT_TIMEOUT)?;
        let timeout = CLAMD_CONNECT_TIMEOUT;
        stream.set_read_timeout(Some(timeout))?;
        stream.set_write_timeout(Some(timeout))?;
        stream.write_all(PING_COMMAND)?;
        let deadline = Instant::now() + timeout;
        let mut reply = Vec::with_capacity(8);
        let mut byte = [0_u8; 1];
        loop {
            let remaining = deadline.checked_duration_since(Instant::now()).ok_or_else(|| {
                ClamdClientError::Io(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "ClamD PING response exceeded its deadline",
                ))
            })?;
            stream.set_read_timeout(Some(remaining.min(IO_POLL_INTERVAL)))?;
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
                Err(error)
                    if error.kind() == io::ErrorKind::TimedOut
                        || error.kind() == io::ErrorKind::WouldBlock
                        || error.kind() == io::ErrorKind::Interrupted =>
                {
                    continue;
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

    /// Resolves the opaque handle and streams its read-only FD. No path fallback exists.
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
        peer.ensure_alive().map_err(ClamdClientError::Resolver)?;
        let file = resolver
            .resolve_readonly(request.object(), peer)
            .map_err(ClamdClientError::Resolver)?;
        peer.ensure_alive().map_err(ClamdClientError::Resolver)?;
        let result = self.scan_fd(request, file.as_fd(), cancelled, deadline)?;
        peer.ensure_alive().map_err(ClamdClientError::Resolver)?;
        Ok(result)
    }

    fn scan_fd(
        &self,
        request: &ScanRequest,
        file: BorrowedFd<'_>,
        cancelled: &AtomicBool,
        deadline: Instant,
    ) -> Result<ScanResult, ClamdClientError> {
        let access_flags = fcntl(file, FcntlArg::F_GETFL).map_err(ClamdClientError::Metadata)?;
        if access_flags & 0b11 != 0
            || OFlag::from_bits_truncate(access_flags).contains(OFlag::O_PATH)
        {
            return Err(ClamdClientError::InvalidDescriptorAccess);
        }
        let metadata = fstat(file).map_err(ClamdClientError::Metadata)?;
        if !SFlag::from_bits_truncate(metadata.st_mode).contains(SFlag::S_IFREG) {
            return Ok(incomplete_result(
                request,
                ScanIncompleteReason::UnsupportedFormat,
            ));
        }
        if metadata.st_size < 0 {
            return Ok(incomplete_result(
                request,
                ScanIncompleteReason::FileTooLarge,
            ));
        }
        let file_size = metadata.st_size as u64;
        if file_size > request.budget().file_size_limit_bytes()
            || file_size > MAX_CLAMD_STREAM_BYTES
        {
            return Ok(incomplete_result(
                request,
                ScanIncompleteReason::FileTooLarge,
            ));
        }
        let io_limit_bytes = request.budget().io_limit_bytes();
        if file_size > io_limit_bytes {
            return Ok(incomplete_result(
                request,
                ScanIncompleteReason::BudgetExceeded,
            ));
        }
        let initial_identity = metadata_identity(&metadata);
        if let Err(error) = check_progress(cancelled, deadline) {
            let reason = match error {
                ClamdClientError::Cancelled => ScanIncompleteReason::Cancelled,
                ClamdClientError::DeadlineExceeded => ScanIncompleteReason::BudgetExceeded,
                other => return Err(other),
            };
            return Ok(incomplete_result(request, reason));
        }

        // FileExt::read_at uses positioned reads, so the broker's shared FD offset is untouched.
        let read_file =
            File::from(dup(file).map_err(|error| {
                ClamdClientError::Io(io::Error::from_raw_os_error(error as i32))
            })?);
        let connect_timeout = deadline
            .checked_duration_since(Instant::now())
            .ok_or(ClamdClientError::DeadlineExceeded)?
            .min(CLAMD_CONNECT_TIMEOUT);
        let mut stream = connect_unix_stream(&self.socket_path, connect_timeout)?;
        match send_instream(
            &mut stream,
            &read_file,
            file_size,
            io_limit_bytes,
            cancelled,
            deadline,
        ) {
            Ok(()) => {}
            Err(ClamdClientError::Cancelled) => {
                return Ok(incomplete_result(request, ScanIncompleteReason::Cancelled));
            }
            Err(ClamdClientError::DeadlineExceeded) | Err(ClamdClientError::IoBudgetExceeded) => {
                return Ok(incomplete_result(
                    request,
                    ScanIncompleteReason::BudgetExceeded,
                ));
            }
            Err(ClamdClientError::ObjectChangedDuringRead) => {
                return Ok(incomplete_result(
                    request,
                    ScanIncompleteReason::ObjectChangedDuringScan,
                ));
            }
            Err(error) => return Err(error),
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
        let final_metadata = fstat(file).map_err(ClamdClientError::Metadata)?;
        if metadata_identity(&final_metadata) != initial_identity {
            return Ok(incomplete_result(
                request,
                ScanIncompleteReason::ObjectChangedDuringScan,
            ));
        }
        Ok(ScanResult::new(request.request_id(), verdict))
    }
}


/// Establishes a nonblocking AF_UNIX connection with an explicit deadline.
///
/// The descriptor is switched back to blocking mode only after the kernel
/// reports successful connection and SO_ERROR is clear. This lets the normal
/// read/write timeout and cancellation paths operate on the returned stream.
fn connect_unix_stream(path: &Path, timeout: Duration) -> io::Result<UnixStream> {
    use std::os::fd::AsRawFd;

    let path_bytes = path.as_os_str().as_bytes();
    let path_limit = unsafe { std::mem::zeroed::<libc::sockaddr_un>() }.sun_path.len();
    if path_bytes.is_empty() || path_bytes.contains(&0) || path_bytes.len() >= path_limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "ClamD Unix socket path is empty, contains NUL, or exceeds sun_path",
        ));
    }

    // SAFETY: zero is a valid initial representation for sockaddr_un; fields
    // are populated below and the structure remains alive through connect().
    let mut address = unsafe { std::mem::zeroed::<libc::sockaddr_un>() };
    address.sun_family = libc::AF_UNIX as libc::sa_family_t;
    for (destination, source) in address.sun_path.iter_mut().zip(path_bytes.iter().copied()) {
        *destination = source as libc::c_char;
    }
    let address_length = (std::mem::offset_of!(libc::sockaddr_un, sun_path)
        + path_bytes.len()
        + 1) as libc::socklen_t;

    // SAFETY: socket returns a new descriptor; ownership is immediately
    // transferred to OwnedFd, including all error paths below.
    let raw_fd = unsafe {
        libc::socket(
            libc::AF_UNIX,
            libc::SOCK_STREAM | libc::SOCK_CLOEXEC | libc::SOCK_NONBLOCK,
            0,
        )
    };
    if raw_fd < 0 {
        return Err(io::Error::last_os_error());
    }
    let descriptor = unsafe { OwnedFd::from_raw_fd(raw_fd) };
    // SAFETY: address and address_length describe the initialized sockaddr_un.
    let connected = unsafe {
        libc::connect(
            descriptor.as_raw_fd(),
            (&address as *const libc::sockaddr_un).cast(),
            address_length,
        )
    };
    if connected < 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::EINPROGRESS)
            && error.raw_os_error() != Some(libc::EAGAIN)
        {
            return Err(error);
        }

        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline
                .checked_duration_since(Instant::now())
                .ok_or_else(|| io::Error::new(io::ErrorKind::TimedOut, "ClamD connect timed out"))?;
            let millis = remaining.as_millis().clamp(1, i32::MAX as u128) as i32;
            let mut poll_descriptor = libc::pollfd {
                fd: descriptor.as_raw_fd(),
                events: libc::POLLOUT,
                revents: 0,
            };
            // SAFETY: poll_descriptor is a valid single-element poll array.
            let result = unsafe { libc::poll(&mut poll_descriptor, 1, millis) };
            if result == 0 {
                return Err(io::Error::new(io::ErrorKind::TimedOut, "ClamD connect timed out"));
            }
            if result < 0 {
                let error = io::Error::last_os_error();
                if error.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(error);
            }
            let mut socket_error: libc::c_int = 0;
            let mut length = std::mem::size_of_val(&socket_error) as libc::socklen_t;
            // SAFETY: getsockopt writes one initialized c_int into socket_error.
            let result = unsafe {
                libc::getsockopt(
                    descriptor.as_raw_fd(),
                    libc::SOL_SOCKET,
                    libc::SO_ERROR,
                    (&mut socket_error as *mut libc::c_int).cast(),
                    &mut length,
                )
            };
            if result < 0 {
                return Err(io::Error::last_os_error());
            }
            if socket_error != 0 {
                return Err(io::Error::from_raw_os_error(socket_error));
            }
            break;
        }
    }

    // SAFETY: fcntl operates on our owned descriptor; restore blocking mode
    // before constructing the standard UnixStream used by timeout-aware I/O.
    let flags = unsafe { libc::fcntl(descriptor.as_raw_fd(), libc::F_GETFL) };
    if flags < 0 || unsafe {
        libc::fcntl(descriptor.as_raw_fd(), libc::F_SETFL, flags & !libc::O_NONBLOCK)
    } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(UnixStream::from(descriptor))
}

fn metadata_identity(metadata: &nix::sys::stat::FileStat) -> (u64, u64, i64, i64, i64, i64, i64) {
    (
        metadata.st_dev,
        metadata.st_ino,
        metadata.st_size,
        metadata.st_mtime,
        metadata.st_mtime_nsec,
        metadata.st_ctime,
        metadata.st_ctime_nsec,
    )
}

fn check_progress(cancelled: &AtomicBool, deadline: Instant) -> Result<(), ClamdClientError> {
    if cancelled.load(Ordering::Acquire) {
        return Err(ClamdClientError::Cancelled);
    }
    if Instant::now() >= deadline {
        return Err(ClamdClientError::DeadlineExceeded);
    }
    Ok(())
}

fn send_instream(
    stream: &mut UnixStream,
    file: &File,
    file_size: u64,
    io_limit_bytes: u64,
    cancelled: &AtomicBool,
    deadline: Instant,
) -> Result<(), ClamdClientError> {
    write_all_cancellable(stream, INSTREAM_COMMAND, cancelled, deadline)?;
    let mut buffer = vec![0_u8; INSTREAM_CHUNK_BYTES];
    let mut offset = 0_u64;
    while offset < file_size {
        check_progress(cancelled, deadline)?;
        let wanted = (file_size - offset).min(INSTREAM_CHUNK_BYTES as u64) as usize;
        let read = loop {
            check_progress(cancelled, deadline)?;
            match file.read_at(&mut buffer[..wanted], offset) {
                Ok(0) => return Err(ClamdClientError::ObjectChangedDuringRead),
                Ok(count) => break count,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(ClamdClientError::Io(error)),
            }
        };
        let next_offset = offset
            .checked_add(read as u64)
            .ok_or(ClamdClientError::IoBudgetExceeded)?;
        if next_offset > io_limit_bytes {
            return Err(ClamdClientError::IoBudgetExceeded);
        }
        let length = (read as u32).to_be_bytes();
        write_all_cancellable(stream, &length, cancelled, deadline)?;
        write_all_cancellable(stream, &buffer[..read], cancelled, deadline)?;
        offset = offset.saturating_add(read as u64);
    }
    write_all_cancellable(stream, &[0_u8; 4], cancelled, deadline)
}

fn write_all_cancellable(
    stream: &mut UnixStream,
    mut bytes: &[u8],
    cancelled: &AtomicBool,
    deadline: Instant,
) -> Result<(), ClamdClientError> {
    while !bytes.is_empty() {
        check_progress(cancelled, deadline)?;
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .ok_or(ClamdClientError::DeadlineExceeded)?;
        stream.set_write_timeout(Some(remaining.min(IO_POLL_INTERVAL)))?;
        match stream.write(bytes) {
            Ok(0) => {
                return Err(ClamdClientError::Io(io::Error::new(
                    io::ErrorKind::WriteZero,
                    "ClamD closed the INSTREAM connection during upload",
                )));
            }
            Ok(written) => bytes = &bytes[written..],
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error)
                if error.kind() == io::ErrorKind::TimedOut
                    || error.kind() == io::ErrorKind::WouldBlock =>
            {
                continue;
            }
            Err(error) => return Err(ClamdClientError::Io(error)),
        }
    }
    Ok(())
}

fn read_reply(
    stream: &mut UnixStream,
    cancelled: &AtomicBool,
    deadline: Instant,
) -> Result<Vec<u8>, ClamdClientError> {
    let mut reply = Vec::with_capacity(128);
    let mut byte = [0_u8; 1];
    loop {
        check_progress(cancelled, deadline)?;
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .ok_or(ClamdClientError::DeadlineExceeded)?;
        stream.set_read_timeout(Some(remaining.min(IO_POLL_INTERVAL)))?;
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
                    || error.kind() == io::ErrorKind::WouldBlock
                    || error.kind() == io::ErrorKind::Interrupted =>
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

#[cfg(test)]
#[path = "../../tests/unit/clamd_client.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/unit/clamd_client_support.rs"]
pub(crate) mod test_support;
