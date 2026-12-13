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
    os::fd::{AsFd, BorrowedFd, OwnedFd},
    os::unix::{fs::FileExt, net::UnixStream},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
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

const CLAMD_SOCKET_PATH: &str = "/run/clamd.scan/clamd.sock";
const PING_COMMAND: &[u8] = b"zPING\0";
const INSTREAM_CHUNK_BYTES: usize = 64 * 1024;
// Keep this ceiling aligned with Fedora's explicit StreamMaxLength setting.
const MAX_CLAMD_STREAM_BYTES: u64 = 100 * 1024 * 1024;
const IO_POLL_INTERVAL: Duration = Duration::from_millis(100);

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

    #[cfg(test)]
    pub(crate) const fn for_test(pid: i32, uid: u32, gid: u32) -> Self {
        Self { pid, uid, gid }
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
        let mut stream = UnixStream::connect(&self.socket_path)?;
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
        let mut stream = UnixStream::connect(&self.socket_path)?;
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

fn metadata_identity(metadata: &nix::sys::stat::FileStat) -> (u64, u64, i64, i64, i64, i64, i64) {
    (
        metadata.st_dev as u64,
        metadata.st_ino as u64,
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
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn read_reply_rejects_eof_without_protocol_terminator() {
        let (mut reader, mut writer) = UnixStream::pair().expect("socket pair");
        writer
            .write_all(b"stream: OK")
            .expect("write truncated reply");
        drop(writer);

        let error = read_reply(
            &mut reader,
            &AtomicBool::new(false),
            Instant::now() + Duration::from_secs(1),
        )
        .expect_err("unterminated reply must fail");

        assert!(matches!(
            error,
            ClamdClientError::Protocol(ClamdProtocolError::MissingTerminator)
        ));
    }

    #[test]
    fn read_reply_accepts_the_exact_protocol_size_limit() {
        let (mut reader, mut writer) = UnixStream::pair().expect("socket pair");
        let expected = vec![b'x'; MAX_REPLY_BYTES];
        writer.write_all(&expected).expect("write bounded reply");
        writer.write_all(&[0]).expect("write terminator");
        drop(writer);

        let reply = read_reply(
            &mut reader,
            &AtomicBool::new(false),
            Instant::now() + Duration::from_secs(1),
        )
        .expect("reply at the limit is validly framed");

        assert_eq!(reply, expected);
    }

    #[test]
    fn read_reply_rejects_a_reply_one_byte_over_the_limit() {
        let (mut reader, mut writer) = UnixStream::pair().expect("socket pair");
        writer
            .write_all(&vec![b'x'; MAX_REPLY_BYTES + 1])
            .expect("write oversized reply");
        writer.write_all(&[0]).expect("write terminator");
        drop(writer);

        let error = read_reply(
            &mut reader,
            &AtomicBool::new(false),
            Instant::now() + Duration::from_secs(1),
        )
        .expect_err("oversized reply must fail");

        assert!(matches!(
            error,
            ClamdClientError::Protocol(ClamdProtocolError::ReplyTooLarge)
        ));
    }

    #[test]
    fn read_reply_deadline_expires_when_daemon_stalls_after_partial_verdict() {
        let (mut reader, mut writer) = UnixStream::pair().expect("socket pair");
        writer
            .write_all(b"stream: ")
            .expect("write partial verdict");
        let started = Instant::now();
        let error = read_reply(
            &mut reader,
            &AtomicBool::new(false),
            started + Duration::from_millis(180),
        )
        .expect_err("partial verdict without terminator must time out");

        assert!(matches!(error, ClamdClientError::DeadlineExceeded));
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "stalled verdict must not hold the worker indefinitely"
        );
    }

    #[test]
    fn read_reply_observes_cancellation_while_waiting_for_daemon() {
        let (mut reader, _writer) = UnixStream::pair().expect("socket pair");
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        let worker = std::thread::spawn(move || {
            read_reply(
                &mut reader,
                &worker_cancelled,
                Instant::now() + Duration::from_secs(5),
            )
        });

        std::thread::sleep(Duration::from_millis(30));
        cancelled.store(true, Ordering::Release);
        let error = worker
            .join()
            .expect("reply reader thread")
            .expect_err("cancelled wait must stop without a verdict");

        assert!(matches!(error, ClamdClientError::Cancelled));
    }

    #[test]
    fn read_reply_stops_immediately_when_cancelled() {
        let (mut reader, _writer) = UnixStream::pair().expect("socket pair");
        let cancelled = AtomicBool::new(true);

        let error = read_reply(
            &mut reader,
            &cancelled,
            Instant::now() + Duration::from_secs(1),
        )
        .expect_err("cancelled read must stop");

        assert!(matches!(error, ClamdClientError::Cancelled));
    }

    #[test]
    fn upload_write_fails_when_clamd_closes_the_socket() {
        let (mut writer, reader) = UnixStream::pair().expect("socket pair");
        drop(reader);

        let error = write_all_cancellable(
            &mut writer,
            b"zINSTREAM\0",
            &AtomicBool::new(false),
            Instant::now() + Duration::from_secs(1),
        )
        .expect_err("closed peer must fail upload");

        assert!(matches!(error, ClamdClientError::Io(_)));
    }

    #[test]
    fn upload_write_observes_cancellation_before_sending() {
        let (mut writer, mut reader) = UnixStream::pair().expect("socket pair");
        let cancelled = AtomicBool::new(true);

        let error = write_all_cancellable(
            &mut writer,
            b"zINSTREAM\0",
            &cancelled,
            Instant::now() + Duration::from_secs(1),
        )
        .expect_err("cancelled upload must stop");

        assert!(matches!(error, ClamdClientError::Cancelled));
        reader
            .set_nonblocking(true)
            .expect("enable nonblocking read");
        let mut received = [0_u8; 16];
        assert!(
            matches!(reader.read(&mut received), Err(ref error) if error.kind() == io::ErrorKind::WouldBlock),
            "cancelled upload must not send any bytes"
        );
    }

    #[test]
    fn upload_deadline_expires_when_peer_stops_consuming_partial_stream() {
        let path =
            std::env::temp_dir().join(format!("aurea-clamd-stalled-upload-{}", std::process::id()));
        let mut file = File::create(&path).expect("create upload fixture");
        file.set_len(16 * 1024 * 1024).expect("size upload fixture");
        let file = File::open(&path).expect("open upload fixture");
        let (mut writer, _reader) = UnixStream::pair().expect("socket pair");

        let error = send_instream(
            &mut writer,
            &file,
            16 * 1024 * 1024,
            16 * 1024 * 1024,
            &AtomicBool::new(false),
            Instant::now() + Duration::from_millis(150),
        )
        .expect_err("stalled peer must exhaust the upload deadline");

        assert!(matches!(error, ClamdClientError::DeadlineExceeded));
        drop(file);
        std::fs::remove_file(path).expect("remove upload fixture");
    }

    #[test]
    fn metadata_identity_changes_when_scanned_file_is_modified() {
        let path =
            std::env::temp_dir().join(format!("aurea-clamd-mutated-object-{}", std::process::id()));
        std::fs::write(&path, b"before").expect("create object fixture");
        let file = File::open(&path).expect("open object fixture");
        let before = metadata_identity(&fstat(file.as_fd()).expect("initial metadata"));

        std::fs::write(&path, b"after-with-different-size")
            .expect("modify object while scan is in progress");
        let after = metadata_identity(&fstat(file.as_fd()).expect("final metadata"));

        assert_ne!(
            before, after,
            "metadata identity must detect an object whose contents changed"
        );
        drop(file);
        std::fs::remove_file(path).expect("remove object fixture");
    }
}
