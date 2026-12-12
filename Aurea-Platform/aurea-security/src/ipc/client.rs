// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield IPC client
// Copyright (C) 2026 Alessandro Ceccarelli

//! Private transport adapter for the engine-independent ShieldScanService.
//! A trusted integration must still authorize the application before use.

use std::{
    io::{self, IoSlice, Read, Write},
    os::{
        fd::{AsRawFd, BorrowedFd},
        unix::net::UnixStream,
    },
    path::{Path, PathBuf},
    time::Duration,
};

use aurea_desktop_api::security::{
    ScanIncompleteReason, ScanObjectHandle, ScanSignatureId, ScanTrigger, ShieldScanOutcome,
    ShieldScanService,
};
use nix::sys::socket::{ControlMessage, MsgFlags, sendmsg};

use super::protocol::{BrokerOperation, ScanObjectCommand, decode_handle_payload, encode_header};

const SOCKET_PATH: &str = "/run/aurea-shield/broker/broker.sock";
const FD_MARKER: &[u8] = &[0xD1];
const RESPONSE_OK: u8 = 0;
const MAX_RESPONSE_BYTES: usize = 256;

/// Client for the restricted broker socket; not a public direct ClamD client.
#[derive(Debug, Clone)]
pub struct ShieldIpcClient {
    socket_path: PathBuf,
}

impl Default for ShieldIpcClient {
    fn default() -> Self {
        Self::new()
    }
}

impl ShieldIpcClient {
    pub fn new() -> Self {
        Self {
            socket_path: PathBuf::from(SOCKET_PATH),
        }
    }
    pub fn with_socket_path(path: impl AsRef<Path>) -> Self {
        Self {
            socket_path: path.as_ref().to_path_buf(),
        }
    }

    fn connect(&self) -> io::Result<UnixStream> {
        let stream = UnixStream::connect(&self.socket_path)?;
        stream.set_read_timeout(Some(Duration::from_secs(120)))?;
        stream.set_write_timeout(Some(Duration::from_secs(10)))?;
        Ok(stream)
    }

    fn register(
        &self,
        stream: &mut UnixStream,
        file: BorrowedFd<'_>,
    ) -> io::Result<ScanObjectHandle> {
        send_frame(stream, BrokerOperation::RegisterObject, &[])?;
        let fds = [file.as_raw_fd()];
        let ancillary = [ControlMessage::ScmRights(&fds)];
        let iov = [IoSlice::new(FD_MARKER)];
        let sent = sendmsg::<()>(
            stream.as_raw_fd(),
            &iov,
            &ancillary,
            MsgFlags::MSG_NOSIGNAL,
            None,
        )
        .map_err(errno_to_io)?;
        if sent != FD_MARKER.len() {
            return Err(io::Error::new(
                io::ErrorKind::WriteZero,
                "descriptor marker not sent",
            ));
        }
        let response = read_response(stream)?;
        decode_handle_payload(&response).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid registered object handle",
            )
        })
    }

    fn scan(
        &self,
        stream: &mut UnixStream,
        object: ScanObjectHandle,
        trigger: ScanTrigger,
    ) -> io::Result<ShieldScanOutcome> {
        let command = ScanObjectCommand { object, trigger };
        send_frame(stream, BrokerOperation::ScanObject, &command.encode())?;
        decode_verdict(&read_response(stream)?)
    }

    fn revoke(&self, stream: &mut UnixStream, object: ScanObjectHandle) -> io::Result<()> {
        send_frame(stream, BrokerOperation::RevokeObject, object.as_bytes())?;
        let response = read_response(stream)?;
        match response.as_slice() {
            [1] => Ok(()),
            [0] => Err(io::Error::new(
                io::ErrorKind::NotFound,
                "Shield object was not registered",
            )),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid revoke reply",
            )),
        }
    }
}

impl ShieldScanService for ShieldIpcClient {
    fn scan_open_file(
        &self,
        file: BorrowedFd<'_>,
        trigger: ScanTrigger,
    ) -> io::Result<ShieldScanOutcome> {
        // Keep registration, scan and explicit revocation on one authenticated
        // connection. If the client disappears, server teardown also reclaims
        // every remaining object associated with this exact peer identity.
        let mut stream = self.connect()?;
        let object = self.register(&mut stream, file)?;
        let outcome = self.scan(&mut stream, object, trigger);
        let cleanup = self.revoke(&mut stream, object);
        match (outcome, cleanup) {
            (Err(error), _) => Err(error),
            (Ok(_), Err(error)) => Err(error),
            (Ok(result), Ok(())) => Ok(result),
        }
    }
}

fn send_frame(
    stream: &mut UnixStream,
    operation: BrokerOperation,
    payload: &[u8],
) -> io::Result<()> {
    let header = encode_header(operation, payload.len()).map_err(|_| {
        io::Error::new(io::ErrorKind::InvalidInput, "invalid broker request length")
    })?;
    stream.write_all(&header)?;
    stream.write_all(payload)
}

fn read_response(stream: &mut UnixStream) -> io::Result<Vec<u8>> {
    let mut header = [0_u8; 3];
    stream.read_exact(&mut header)?;
    let len = u16::from_be_bytes([header[1], header[2]]) as usize;
    if len > MAX_RESPONSE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "broker response exceeds limit",
        ));
    }
    let mut payload = vec![0_u8; len];
    stream.read_exact(&mut payload)?;
    match header[0] {
        RESPONSE_OK => Ok(payload),
        1 => Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Shield request rejected",
        )),
        2 => Err(io::Error::other("Shield broker could not complete request")),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "unknown Shield response status",
        )),
    }
}

fn decode_verdict(payload: &[u8]) -> io::Result<ShieldScanOutcome> {
    match payload {
        [0] => Ok(ShieldScanOutcome::Clean),
        [1, len, signature @ ..] if signature.len() == usize::from(*len) => {
            let text = std::str::from_utf8(signature).map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidData, "invalid signature encoding")
            })?;
            let signature_id = ScanSignatureId::new(text).map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidData, "invalid signature identifier")
            })?;
            Ok(ShieldScanOutcome::ThreatDetected { signature_id })
        }
        [2, code] => {
            let reason = match code {
                1 => ScanIncompleteReason::BudgetExceeded,
                2 => ScanIncompleteReason::FileTooLarge,
                3 => ScanIncompleteReason::UnsupportedFormat,
                4 => ScanIncompleteReason::EncryptedOrPasswordProtected,
                5 => ScanIncompleteReason::ObjectChangedDuringScan,
                6 => ScanIncompleteReason::Cancelled,
                7 => ScanIncompleteReason::EngineError,
                8 => ScanIncompleteReason::DatabaseUnavailable,
                9 => ScanIncompleteReason::DatabaseStale,
                _ => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "unknown incomplete reason",
                    ));
                }
            };
            Ok(ShieldScanOutcome::Incomplete { reason })
        }
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid Shield scan verdict",
        )),
    }
}

fn errno_to_io(error: nix::errno::Errno) -> io::Error {
    io::Error::from_raw_os_error(error as i32)
}
