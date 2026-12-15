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
    ClipboardHistoryEntry, ClipboardHistoryEntryId, ClipboardHistoryQuery, ClipboardMimeType,
    ClipboardOffer, ClipboardOfferId, ClipboardWriteOffer, MAX_CLIPBOARD_CHUNK_BYTES,
    MAX_CLIPBOARD_TRANSFER_BYTES,
};

use super::{CLIPBOARD_MAX_FRAME_BYTES, ClipboardIpcRequest, ClipboardOperation, encode_header};

const RESPONSE_OK: u8 = 0;
const RESPONSE_REJECTED: u8 = 1;
const RESPONSE_FAILED: u8 = 2;
const RESPONSE_PERMISSION_REQUIRED: u8 = 5;
const RESPONSE_STREAM_CHUNK: u8 = 3;
const RESPONSE_STREAM_FINISHED: u8 = 4;

#[derive(Debug)]
pub enum ClipboardIpcClientError {
    Io(io::Error),
    Rejected,
    PermissionRequired,
    Unavailable,
    InvalidResponse,
    TransferTooLarge,
}

impl std::fmt::Display for ClipboardIpcClientError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "Clipboard IPC transport error: {error}"),
            Self::Rejected => formatter.write_str("Clipboard IPC request was rejected"),
            Self::PermissionRequired => {
                formatter.write_str("Clipboard permission requires user consent")
            }
            Self::Unavailable => formatter.write_str("Clipboard service is unavailable"),
            Self::InvalidResponse => {
                formatter.write_str("Clipboard IPC returned an invalid response")
            }
            Self::TransferTooLarge => {
                formatter.write_str("Clipboard transfer exceeded the client limit")
            }
        }
    }
}

impl std::error::Error for ClipboardIpcClientError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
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

    pub fn current(&mut self) -> Result<Option<ClipboardOffer>, ClipboardIpcClientError> {
        let bytes = self.request(ClipboardIpcRequest::Current)?;
        let mut cursor = ResponseCursor::new(&bytes);
        match cursor.read_u8()? {
            0 => {
                cursor.finish()?;
                Ok(None)
            }
            1 => {
                let id = ClipboardOfferId::from_provider(cursor.read_nonzero_u64()?);
                let count = cursor.read_u8()? as usize;
                if count == 0 || count > aurea_desktop_api::clipboard::MAX_CLIPBOARD_MIME_TYPES {
                    return Err(ClipboardIpcClientError::InvalidResponse);
                }
                let mut mime_types = Vec::with_capacity(count);
                for _ in 0..count {
                    mime_types.push(cursor.read_mime()?);
                }
                cursor.finish()?;
                ClipboardOffer::new(id, mime_types)
                    .map(Some)
                    .map_err(|_| ClipboardIpcClientError::InvalidResponse)
            }
            _ => Err(ClipboardIpcClientError::InvalidResponse),
        }
    }

    pub fn begin_write(
        &mut self,
        offer: ClipboardWriteOffer,
    ) -> Result<u64, ClipboardIpcClientError> {
        let response = self.request(ClipboardIpcRequest::BeginWrite { offer })?;
        let bytes: [u8; 8] = response
            .try_into()
            .map_err(|_| ClipboardIpcClientError::InvalidResponse)?;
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

    pub fn finish_write(&mut self, transfer_id: u64) -> Result<u64, ClipboardIpcClientError> {
        let response = self.request(ClipboardIpcRequest::FinishWrite { transfer_id })?;
        let bytes: [u8; 8] = response
            .try_into()
            .map_err(|_| ClipboardIpcClientError::InvalidResponse)?;
        let offer_id = u64::from_be_bytes(bytes);
        if offer_id == 0 {
            let _ = self.stream.shutdown(Shutdown::Both);
            return Err(ClipboardIpcClientError::InvalidResponse);
        }
        Ok(offer_id)
    }

    pub fn cancel_write(&mut self, transfer_id: u64) -> Result<(), ClipboardIpcClientError> {
        self.request(ClipboardIpcRequest::CancelTransfer { transfer_id })?;
        Ok(())
    }

    pub fn list_history(
        &mut self,
        query: ClipboardHistoryQuery,
    ) -> Result<Vec<ClipboardHistoryEntry>, ClipboardIpcClientError> {
        let bytes = self.request(ClipboardIpcRequest::ListHistory { query })?;
        let mut cursor = ResponseCursor::new(&bytes);
        let count = cursor.read_u16()? as usize;
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            let id = ClipboardHistoryEntryId::from_service(cursor.read_nonzero_u64()?);
            let created_at_unix_millis = cursor.read_u64()?;
            let content_bytes = cursor.read_u64()?;
            let mime_count = cursor.read_u8()? as usize;
            if mime_count == 0
                || mime_count > aurea_desktop_api::clipboard::MAX_CLIPBOARD_MIME_TYPES
            {
                return Err(ClipboardIpcClientError::InvalidResponse);
            }
            let mut mime_types = Vec::with_capacity(mime_count);
            for _ in 0..mime_count {
                mime_types.push(cursor.read_mime()?);
            }
            let text_preview = match cursor.read_u8()? {
                0 => None,
                1 => Some(cursor.read_string()?),
                _ => return Err(ClipboardIpcClientError::InvalidResponse),
            };
            entries.push(ClipboardHistoryEntry {
                id,
                created_at_unix_millis,
                mime_types,
                content_bytes,
                text_preview,
            });
        }
        cursor.finish()?;
        Ok(entries)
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
        let payload = request
            .encode_payload()
            .map_err(|_| ClipboardIpcClientError::InvalidResponse)?;
        self.send_request(operation, &payload)?;
        let response = self.read_response();
        let result = match response {
            Ok((RESPONSE_OK, payload)) => Ok(payload),
            Ok((RESPONSE_REJECTED, _)) => Err(ClipboardIpcClientError::Rejected),
            Ok((RESPONSE_PERMISSION_REQUIRED, _)) => {
                Err(ClipboardIpcClientError::PermissionRequired)
            }
            Ok((RESPONSE_FAILED, _)) => Err(ClipboardIpcClientError::Unavailable),
            Ok(_) => Err(ClipboardIpcClientError::InvalidResponse),
            Err(error) => Err(error),
        };
        if matches!(
            result,
            Err(ClipboardIpcClientError::InvalidResponse | ClipboardIpcClientError::Io(_))
        ) {
            let _ = self.stream.shutdown(Shutdown::Both);
        }
        result
    }

    fn read_to(
        &mut self,
        request: ClipboardIpcRequest,
        sink: &mut dyn Write,
    ) -> Result<u64, ClipboardIpcClientError> {
        let operation = request.operation();
        let payload = request
            .encode_payload()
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
                        total = total
                            .checked_add(chunk.len() as u64)
                            .filter(|value| *value <= MAX_CLIPBOARD_TRANSFER_BYTES)
                            .ok_or(ClipboardIpcClientError::TransferTooLarge)?;
                        sink.write_all(&chunk)?;
                    }
                    RESPONSE_STREAM_FINISHED if chunk.is_empty() => return Ok(total),
                    RESPONSE_REJECTED => return Err(ClipboardIpcClientError::Rejected),
                    RESPONSE_PERMISSION_REQUIRED => {
                        return Err(ClipboardIpcClientError::PermissionRequired);
                    }
                    RESPONSE_FAILED => return Err(ClipboardIpcClientError::Unavailable),
                    _ => return Err(ClipboardIpcClientError::InvalidResponse),
                }
            }
        })();
        if matches!(
            result,
            Err(ClipboardIpcClientError::Io(_)
                | ClipboardIpcClientError::Unavailable
                | ClipboardIpcClientError::InvalidResponse
                | ClipboardIpcClientError::TransferTooLarge)
        ) {
            // A partial stream cannot be resumed safely. Terminal permission
            // and service responses remain framed and do not poison the socket.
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
        match status {
            RESPONSE_OK | RESPONSE_REJECTED | RESPONSE_FAILED | RESPONSE_PERMISSION_REQUIRED
                if length <= CLIPBOARD_MAX_FRAME_BYTES => {}
            RESPONSE_STREAM_CHUNK if length > 0 && length <= MAX_CLIPBOARD_CHUNK_BYTES => {}
            RESPONSE_STREAM_FINISHED if length == 0 => {}
            _ => return Err(ClipboardIpcClientError::InvalidResponse),
        }
        if matches!(
            status,
            RESPONSE_REJECTED | RESPONSE_FAILED | RESPONSE_PERMISSION_REQUIRED
        ) && length != 0
        {
            return Err(ClipboardIpcClientError::InvalidResponse);
        }
        let mut payload = vec![0_u8; length];
        self.stream.read_exact(&mut payload)?;
        Ok((status, payload))
    }
}

struct ResponseCursor<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> ResponseCursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8], ClipboardIpcClientError> {
        let end = self
            .offset
            .checked_add(length)
            .filter(|end| *end <= self.bytes.len())
            .ok_or(ClipboardIpcClientError::InvalidResponse)?;
        let value = &self.bytes[self.offset..end];
        self.offset = end;
        Ok(value)
    }

    fn read_u8(&mut self) -> Result<u8, ClipboardIpcClientError> {
        Ok(self.take(1)?[0])
    }

    fn read_u16(&mut self) -> Result<u16, ClipboardIpcClientError> {
        Ok(u16::from_be_bytes(self.take(2)?.try_into().unwrap()))
    }

    fn read_u64(&mut self) -> Result<u64, ClipboardIpcClientError> {
        Ok(u64::from_be_bytes(self.take(8)?.try_into().unwrap()))
    }

    fn read_nonzero_u64(&mut self) -> Result<u64, ClipboardIpcClientError> {
        let value = self.read_u64()?;
        if value == 0 {
            return Err(ClipboardIpcClientError::InvalidResponse);
        }
        Ok(value)
    }

    fn read_string(&mut self) -> Result<String, ClipboardIpcClientError> {
        let length = self.read_u16()? as usize;
        String::from_utf8(self.take(length)?.to_vec())
            .map_err(|_| ClipboardIpcClientError::InvalidResponse)
    }

    fn read_mime(&mut self) -> Result<ClipboardMimeType, ClipboardIpcClientError> {
        ClipboardMimeType::new(self.read_string()?)
            .map_err(|_| ClipboardIpcClientError::InvalidResponse)
    }

    fn finish(self) -> Result<(), ClipboardIpcClientError> {
        if self.offset == self.bytes.len() {
            Ok(())
        } else {
            Err(ClipboardIpcClientError::InvalidResponse)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixStream;

    #[test]
    fn response_cursor_decodes_big_endian_fields_and_utf8() {
        let bytes = [0x12, 0x34, 0x00, 0x03, b'a', b'b', b'c'];
        let mut cursor = ResponseCursor::new(&bytes);
        assert_eq!(cursor.read_u16().unwrap(), 0x1234);
        assert_eq!(cursor.read_string().unwrap(), "abc");
        assert!(cursor.finish().is_ok());
    }

    #[test]
    fn response_cursor_rejects_truncated_fields() {
        let mut cursor = ResponseCursor::new(&[0x00, 0x04, b'a']);
        assert!(matches!(
            cursor.read_string(),
            Err(ClipboardIpcClientError::InvalidResponse)
        ));
    }

    #[test]
    fn response_cursor_rejects_invalid_utf8_and_trailing_bytes() {
        let mut invalid_utf8 = ResponseCursor::new(&[0x00, 0x01, 0xff]);
        assert!(matches!(
            invalid_utf8.read_string(),
            Err(ClipboardIpcClientError::InvalidResponse)
        ));

        let trailing = ResponseCursor::new(&[0xaa, 0xbb]);
        assert!(matches!(
            trailing.finish(),
            Err(ClipboardIpcClientError::InvalidResponse)
        ));
    }

    fn write_frame(stream: &mut UnixStream, status: u8, payload: &[u8]) {
        stream.write_all(&[status]).unwrap();
        stream
            .write_all(&(payload.len() as u32).to_be_bytes())
            .unwrap();
        stream.write_all(payload).unwrap();
    }

    #[test]
    fn read_to_streams_multiple_chunks_without_aggregating() {
        use aurea_desktop_api::clipboard::ClipboardMimeType;
        use std::os::unix::net::UnixStream;

        let (mut peer, client_stream) = UnixStream::pair().unwrap();
        write_frame(&mut peer, RESPONSE_STREAM_CHUNK, b"hello ");
        write_frame(&mut peer, RESPONSE_STREAM_CHUNK, b"world");
        write_frame(&mut peer, RESPONSE_STREAM_FINISHED, &[]);

        let mut client = ClipboardIpcClient {
            stream: client_stream,
        };
        let mut output = Vec::new();
        let total = client
            .read_to(
                ClipboardIpcRequest::ReadCurrent {
                    mime_type: ClipboardMimeType::new("text/plain").unwrap(),
                },
                &mut output,
            )
            .unwrap();

        assert_eq!(total, 11);
        assert_eq!(output, b"hello world");
    }

    #[test]
    fn read_to_accepts_an_empty_stream() {
        use aurea_desktop_api::clipboard::ClipboardMimeType;

        let (mut peer, client_stream) = UnixStream::pair().unwrap();
        write_frame(&mut peer, RESPONSE_STREAM_FINISHED, &[]);

        let mut client = ClipboardIpcClient {
            stream: client_stream,
        };
        let mut output = Vec::new();
        let total = client
            .read_to(
                ClipboardIpcRequest::ReadCurrent {
                    mime_type: ClipboardMimeType::new("text/plain").unwrap(),
                },
                &mut output,
            )
            .unwrap();

        assert_eq!(total, 0);
        assert!(output.is_empty());
    }

    #[test]
    fn read_to_closes_connection_after_partial_stream_failure() {
        use aurea_desktop_api::clipboard::ClipboardMimeType;
        use std::os::unix::net::UnixStream;

        let (mut peer, client_stream) = UnixStream::pair().unwrap();
        write_frame(&mut peer, RESPONSE_STREAM_CHUNK, b"partial");
        write_frame(&mut peer, RESPONSE_FAILED, &[]);

        let mut client = ClipboardIpcClient {
            stream: client_stream,
        };
        let mut output = Vec::new();
        assert!(matches!(
            client.read_to(
                ClipboardIpcRequest::ReadCurrent {
                    mime_type: ClipboardMimeType::new("text/plain").unwrap(),
                },
                &mut output,
            ),
            Err(ClipboardIpcClientError::Unavailable)
        ));
        assert_eq!(output, b"partial");
        // The client has sent a request before receiving the terminal
        // failure. Drain those bytes and require EOF to verify shutdown.
        let mut request = Vec::new();
        peer.read_to_end(&mut request).unwrap();
        assert!(!request.is_empty());
    }

    #[test]
    fn response_cursor_rejects_zero_identifiers() {
        let mut cursor = ResponseCursor::new(&[0; 8]);
        assert!(matches!(
            cursor.read_nonzero_u64(),
            Err(ClipboardIpcClientError::InvalidResponse)
        ));
    }

    #[test]
    fn client_rejects_unknown_and_malformed_response_statuses() {
        use std::os::unix::net::UnixStream;

        for frame in [
            vec![9, 0, 0, 0, 0],
            vec![RESPONSE_STREAM_CHUNK, 0, 0, 0, 0],
            vec![RESPONSE_STREAM_FINISHED, 0, 0, 0, 1, b'x'],
            vec![RESPONSE_REJECTED, 0, 0, 0, 1, b'x'],
        ] {
            let (mut writer, reader) = UnixStream::pair().unwrap();
            writer.write_all(&frame).unwrap();
            let mut client = ClipboardIpcClient { stream: reader };
            assert!(matches!(
                client.read_response(),
                Err(ClipboardIpcClientError::InvalidResponse)
            ));
        }
    }

    #[test]
    fn response_cursor_validates_mime_types() {
        let mut valid = ResponseCursor::new(&[
            0x00, 0x0a, b't', b'e', b'x', b't', b'/', b'p', b'l', b'a', b'i', b'n',
        ]);
        assert!(valid.read_mime().is_ok());

        let mut invalid = ResponseCursor::new(&[0x00, 0x00]);
        assert!(matches!(
            invalid.read_mime(),
            Err(ClipboardIpcClientError::InvalidResponse)
        ));
    }
}
