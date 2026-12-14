// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard IPC client
// Copyright (C) 2026 Alessandro Ceccarelli

//! Synchronous Unix-socket client for the bounded Clipboard IPC protocol.
//!
//! Use this client from a worker thread. Read operations deliver each bounded
//! chunk to a caller-provided sink and never aggregate the full payload.

use std::{
    io::{self, Read, Write},
    net::Shutdown,
    os::unix::net::UnixStream,
    path::Path,
};

use aurea_desktop_api::clipboard::{
    ClipboardHistoryEntryId, ClipboardHistoryQuery, ClipboardMimeType,
    ClipboardWriteOffer, MAX_CLIPBOARD_CHUNK_BYTES, MAX_CLIPBOARD_TRANSFER_BYTES,
};

use super::{
    ClipboardIpcRequest, CLIPBOARD_MAX_FRAME_BYTES,
    ClipboardOperation, encode_header,
};

const RESPONSE_OK: u8 = 0;
const RESPONSE_REJECTED: u8 = 1;
const RESPONSE_FAILED: u8 = 2;
const RESPONSE_STREAM_CHUNK: u8 = 3;
const RESPONSE_STREAM_FINISHED: u8 = 4;

#[derive(Debug)]
pub enum ClipboardIpcClientError {
    Io(io::Error),
    Rejected,
    Unavailable,
    InvalidResponse,
    TransferTooLarge,
}

impl From<io::Error> for ClipboardIpcClientError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// One authenticated peer connection. The server obtains identity from the
/// kernel socket credentials; the client never supplies an application ID.
pub struct ClipboardIpcClient {
    stream: UnixStream,
}

impl ClipboardIpcClient {
    pub fn connect(path: impl AsRef<Path>) -> Result<Self, ClipboardIpcClientError> {
        let stream = UnixStream::connect(path)?;
        stream.set_read_timeout(Some(std::time::Duration::from_secs(35)))?;
        stream.set_write_timeout(Some(std::time::Duration::from_secs(10)))?;
        Ok(Self { stream })
    }

    pub fn current_metadata(&mut self) -> Result<Vec<u8>, ClipboardIpcClientError> {
        self.request(ClipboardIpcRequest::Current)
    }

    pub fn begin_write(
        &mut self,
        offer: ClipboardWriteOffer,
    ) -> Result<u64, ClipboardIpcClientError> {
        let response = self.request(ClipboardIpcRequest::BeginWrite { offer })?;
        let bytes: [u8; 8] = response.try_into().map_err(|_| ClipboardIpcClientError::InvalidResponse)?;
        let transfer_id = u64::from_be_bytes(bytes);
        if transfer_id == 0 {
            return Err(ClipboardIpcClientError::InvalidResponse);
        }
        Ok(transfer_id)
    }

    pub fn write_chunk(
        &mut self,
        transfer_id: u64,
        mime_type: ClipboardMimeType,
        bytes: Vec<u8>,
    ) -> Result<(), ClipboardIpcClientError> {
        self.request(ClipboardIpcRequest::WriteChunk {
            transfer_id,
            mime_type,
            bytes,
        })?;
        Ok(())
    }

    pub fn finish_write(
        &mut self,
        transfer_id: u64,
    ) -> Result<u64, ClipboardIpcClientError> {
        let response = self.request(ClipboardIpcRequest::FinishWrite { transfer_id })?;
        let bytes: [u8; 8] = response.try_into().map_err(|_| ClipboardIpcClientError::InvalidResponse)?;
        let offer_id = u64::from_be_bytes(bytes);
        if offer_id == 0 {
            return Err(ClipboardIpcClientError::InvalidResponse);
        }
        Ok(offer_id)
    }

    pub fn cancel_write(
        &mut self,
        transfer_id: u64,
    ) -> Result<(), ClipboardIpcClientError> {
        self.request(ClipboardIpcRequest::CancelTransfer { transfer_id })?;
        Ok(())
    }

    pub fn list_history(
        &mut self,
        query: ClipboardHistoryQuery,
    ) -> Result<Vec<u8>, ClipboardIpcClientError> {
        self.request(ClipboardIpcRequest::ListHistory { query })
    }

    pub fn clear_history(&mut self) -> Result<(), ClipboardIpcClientError> {
        self.request(ClipboardIpcRequest::ClearHistory)?;
        Ok(())
    }

    pub fn read_current_to(
        &mut self,
        mime_type: ClipboardMimeType,
        sink: &mut dyn Write,
    ) -> Result<u64, ClipboardIpcClientError> {
        self.read_to(ClipboardIpcRequest::ReadCurrent { mime_type }, sink)
    }

    pub fn read_history_to(
        &mut self,
        entry: ClipboardHistoryEntryId,
        mime_type: ClipboardMimeType,
        sink: &mut dyn Write,
    ) -> Result<u64, ClipboardIpcClientError> {
        self.read_to(ClipboardIpcRequest::ReadHistory { entry, mime_type }, sink)
    }

    fn request(
        &mut self,
        request: ClipboardIpcRequest,
    ) -> Result<Vec<u8>, ClipboardIpcClientError> {
        let operation = request.operation();
        let payload = request.encode_payload()
            .map_err(|_| ClipboardIpcClientError::InvalidResponse)?;
        self.send_request(operation, &payload)?;
        let (status, response) = self.read_response()?;
        match status {
            RESPONSE_OK => Ok(response),
            RESPONSE_REJECTED => Err(ClipboardIpcClientError::Rejected),
            RESPONSE_FAILED => Err(ClipboardIpcClientError::Unavailable),
            _ => Err(ClipboardIpcClientError::InvalidResponse),
        }
    }

    fn read_to(
        &mut self,
        request: ClipboardIpcRequest,
        sink: &mut dyn Write,
    ) -> Result<u64, ClipboardIpcClientError> {
        let operation = request.operation();
        let payload = request.encode_payload()
            .map_err(|_| ClipboardIpcClientError::InvalidResponse)?;
        self.send_request(operation, &payload)?;

        let result = (|| {
            let mut total = 0_u64;
            loop {
                let (status, chunk) = self.read_response()?;
                match status {
                    RESPONSE_STREAM_CHUNK => {
                        if chunk.is_empty() || chunk.len() > MAX_CLIPBOARD_CHUNK_BYTES {
                            return Err(ClipboardIpcClientError::InvalidResponse);
                        }
                        total = total.checked_add(chunk.len() as u64)
                            .filter(|value| *value <= MAX_CLIPBOARD_TRANSFER_BYTES)
                            .ok_or(ClipboardIpcClientError::TransferTooLarge)?;
                        sink.write_all(&chunk)?;
                    }
                    RESPONSE_STREAM_FINISHED if chunk.is_empty() => return Ok(total),
                    RESPONSE_REJECTED => return Err(ClipboardIpcClientError::Rejected),
                    RESPONSE_FAILED => return Err(ClipboardIpcClientError::Unavailable),
                    _ => return Err(ClipboardIpcClientError::InvalidResponse),
                }
            }
        })();
        if result.is_err() {
            // A partial stream cannot be resumed safely. Closing the socket
            // cancels the provider stream and prevents framing desynchronization.
            let _ = self.stream.shutdown(Shutdown::Both);
        }
        result
    }

    fn send_request(
        &mut self,
        operation: ClipboardOperation,
        payload: &[u8],
    ) -> Result<(), ClipboardIpcClientError> {
        let header = encode_header(operation, payload.len())
            .map_err(|_| ClipboardIpcClientError::InvalidResponse)?;
        self.stream.write_all(&header)?;
        self.stream.write_all(payload)?;
        Ok(())
    }

    fn read_response(&mut self) -> Result<(u8, Vec<u8>), ClipboardIpcClientError> {
        let mut header = [0_u8; 5];
        self.stream.read_exact(&mut header)?;
        let status = header[0];
        let length = u32::from_be_bytes([header[1], header[2], header[3], header[4]]) as usize;
        if length > CLIPBOARD_MAX_FRAME_BYTES {
            return Err(ClipboardIpcClientError::InvalidResponse);
        }
        if status == RESPONSE_STREAM_FINISHED && length != 0 {
            return Err(ClipboardIpcClientError::InvalidResponse);
        }
        let mut payload = vec![0_u8; length];
        self.stream.read_exact(&mut payload)?;
        Ok((status, payload))
    }
}
