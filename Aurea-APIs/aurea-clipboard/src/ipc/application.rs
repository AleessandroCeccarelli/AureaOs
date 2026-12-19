// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard IPC application adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! ApplicationClipboard implementation over the authenticated Unix IPC client.
//!
//! Every operation opens its own peer connection. The server derives the
//! application identity from SO_PEERCRED and applies its permission broker;
//! this adapter never sends caller identity or caches authorization.

use std::{
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Arc,
    thread,
};

use aurea_desktop_api::application::ApplicationContext;
use aurea_desktop_api::clipboard::{
    ApplicationClipboard, CLIPBOARD_TRANSFER_IDLE_TIMEOUT, ClipboardError, ClipboardHistoryEntry,
    ClipboardHistoryEntryId, ClipboardHistoryQuery, ClipboardMimeType, ClipboardOffer,
    ClipboardOfferId, ClipboardReadStream, ClipboardTransferEvent, ClipboardTransferSender,
    ClipboardWriteOffer, ClipboardWriteSource, MAX_CLIPBOARD_CHUNK_BYTES, clipboard_read_stream,
};

use super::client::{ClipboardIpcClient, ClipboardIpcClientError};

/// Builds the standard application context for the current AureaOS session.
///
/// The session runtime directory is supplied by the operating system. The
/// service endpoint is resolved inside this SDK at the fixed AureaOS runtime
/// location; applications neither choose a socket path nor provide an identity.
/// Peer identity and permissions are derived and enforced by the server.
pub fn session_application_context() -> Result<ApplicationContext, ClipboardError> {
    let runtime_directory = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .ok_or(ClipboardError::ProviderUnavailable)?;
    let socket_path = runtime_directory.join("aureaos").join("clipboard.sock");
    let clipboard: Arc<dyn ApplicationClipboard> =
        Arc::new(UnixClipboardApplication::new(socket_path));
    Ok(ApplicationContext::with_clipboard(clipboard))
}

/// Per-application client for the system Clipboard Unix socket.
///
/// The socket path must be supplied by trusted application launch/session
/// configuration. It is not accepted from clipboard request payloads.
#[derive(Clone)]
pub struct UnixClipboardApplication {
    socket_path: PathBuf,
}

impl UnixClipboardApplication {
    pub fn new(path: impl AsRef<Path>) -> Self {
        Self {
            socket_path: path.as_ref().to_path_buf(),
        }
    }

    /// Runs one request on its own authenticated connection.
    ///
    /// A streaming read must never hold a process-wide client lock: independent
    /// reads, writes and metadata requests are allowed to progress concurrently.
    fn with_client<T>(
        &self,
        operation: impl FnOnce(&mut ClipboardIpcClient) -> Result<T, ClipboardIpcClientError>,
    ) -> Result<T, ClipboardError> {
        let mut client =
            ClipboardIpcClient::connect(&self.socket_path).map_err(map_client_error)?;
        operation(&mut client).map_err(map_client_error)
    }

    fn start_read(&self, request: ReadRequest) -> Result<ClipboardReadStream, ClipboardError> {
        let adapter = self.clone();
        let (sender, stream) = clipboard_read_stream();
        thread::Builder::new()
            .name("aurea-clipboard-ipc-read".to_owned())
            .spawn(move || {
                let result = (|| {
                    adapter.with_client(|client| {
                        let mut writer = ClipboardStreamWriter {
                            sender: sender.clone(),
                        };
                        match request {
                            ReadRequest::Current(mime_type) => {
                                client.read_current_to(mime_type, &mut writer)
                            }
                            ReadRequest::History(entry, mime_type) => {
                                client.read_history_to(entry, mime_type, &mut writer)
                            }
                        }
                    })?;
                    Ok::<(), ClipboardError>(())
                })();
                match result {
                    Ok(()) => {
                        let _ = sender.finish();
                    }
                    Err(error) => {
                        let _ = sender.fail(error);
                    }
                }
            })
            .map_err(|_| ClipboardError::TransportFailure)?;
        Ok(stream)
    }
}

enum ReadRequest {
    Current(ClipboardMimeType),
    History(ClipboardHistoryEntryId, ClipboardMimeType),
}

struct ClipboardStreamWriter {
    sender: ClipboardTransferSender,
}

impl Write for ClipboardStreamWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        for chunk in bytes.chunks(MAX_CLIPBOARD_CHUNK_BYTES) {
            self.sender
                .send_chunk(chunk.to_vec())
                .map_err(|error| io::Error::other(format!("Clipboard stream closed: {error:?}")))?;
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl ApplicationClipboard for UnixClipboardApplication {
    fn write(
        &self,
        offer: ClipboardWriteOffer,
        source: Arc<dyn ClipboardWriteSource>,
    ) -> Result<ClipboardOfferId, ClipboardError> {
        let mime_types = offer.mime_types().to_vec();
        // Each staged write owns a dedicated peer connection. A concurrent read
        // cannot serialize behind this potentially long-running source stream.
        let mut client =
            ClipboardIpcClient::connect(&self.socket_path).map_err(map_client_error)?;
        let transfer_id = client.begin_write(offer).map_err(map_client_error)?;

        for mime_type in mime_types {
            let (source_sender, source_stream) = clipboard_read_stream();
            let worker_source = Arc::clone(&source);
            // Keep a cancellation handle outside the worker so timeout,
            // transport failure or an abandoned receiver can stop the
            // application source before we join its producer thread.
            let cancel_source = Arc::clone(&source);
            let worker_mime = mime_type.clone();
            let worker_sender = source_sender.clone();
            let worker = match thread::Builder::new()
                .name("aurea-clipboard-ipc-source".to_owned())
                .spawn(move || {
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        worker_source.stream(&worker_mime, worker_sender.clone())
                    }));
                    match result {
                        Ok(Ok(())) => {
                            let _ = worker_sender.finish();
                        }
                        Ok(Err(error)) => {
                            let _ = worker_sender.fail(error);
                        }
                        Err(_) => {
                            let _ = worker_sender.fail(ClipboardError::TransportFailure);
                        }
                    }
                }) {
                Ok(worker) => worker,
                Err(_) => {
                    // The source worker never started, but the caller may
                    // already have allocated resources for this staged offer.
                    // Release them and revoke the incomplete IPC write.
                    source.cancel();
                    let _ = client.cancel_write(transfer_id);
                    return Err(ClipboardError::TransportFailure);
                }
            };

            let transfer_result = loop {
                match source_stream.recv_timeout(CLIPBOARD_TRANSFER_IDLE_TIMEOUT) {
                    Ok(ClipboardTransferEvent::Chunk(bytes)) => {
                        if let Err(error) =
                            client.write_chunk(transfer_id, mime_type.clone(), bytes)
                        {
                            let _ = client.cancel_write(transfer_id);
                            break Err(map_client_error(error));
                        }
                    }
                    Ok(ClipboardTransferEvent::Finished) => break Ok(()),
                    Ok(ClipboardTransferEvent::Failed(error)) => break Err(error),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                        let _ = client.cancel_write(transfer_id);
                        break Err(ClipboardError::TransportFailure);
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                        let _ = client.cancel_write(transfer_id);
                        break Err(ClipboardError::TransferClosed);
                    }
                }
            };
            drop(source_stream);
            if transfer_result.is_err() {
                // Dropping the bounded receiver signals cancellation to
                // cooperative senders; the source hook also releases any
                // external producer resources before the worker is joined.
                cancel_source.cancel();
            }
            if worker.join().is_err() {
                cancel_source.cancel();
                let _ = client.cancel_write(transfer_id);
                return Err(ClipboardError::TransportFailure);
            }
            if let Err(error) = transfer_result {
                let _ = client.cancel_write(transfer_id);
                return Err(error);
            }
        }

        client
            .finish_write(transfer_id)
            .map(ClipboardOfferId::from_provider)
            .map_err(map_client_error)
    }

    fn current(&self) -> Result<Option<ClipboardOffer>, ClipboardError> {
        self.with_client(ClipboardIpcClient::current)
    }

    fn read_current(
        &self,
        mime_type: &ClipboardMimeType,
    ) -> Result<ClipboardReadStream, ClipboardError> {
        self.start_read(ReadRequest::Current(mime_type.clone()))
    }

    fn history(
        &self,
        query: ClipboardHistoryQuery,
    ) -> Result<Vec<ClipboardHistoryEntry>, ClipboardError> {
        self.with_client(|client| client.list_history(query))
    }

    fn read_history(
        &self,
        entry: ClipboardHistoryEntryId,
        mime_type: &ClipboardMimeType,
    ) -> Result<ClipboardReadStream, ClipboardError> {
        self.start_read(ReadRequest::History(entry, mime_type.clone()))
    }

    fn clear_history(&self) -> Result<(), ClipboardError> {
        self.with_client(ClipboardIpcClient::clear_history)
    }
}

fn map_client_error(error: ClipboardIpcClientError) -> ClipboardError {
    match error {
        ClipboardIpcClientError::Rejected => ClipboardError::PermissionDenied,
        ClipboardIpcClientError::PermissionRequired => ClipboardError::PermissionRequired,
        ClipboardIpcClientError::Unavailable => ClipboardError::ProviderUnavailable,
        ClipboardIpcClientError::TransferTooLarge => ClipboardError::TransferTooLarge,
        ClipboardIpcClientError::InvalidResponse => ClipboardError::TransportFailure,
        ClipboardIpcClientError::Io(error) => match error.kind() {
            io::ErrorKind::PermissionDenied => ClipboardError::PermissionDenied,
            io::ErrorKind::NotFound
            | io::ErrorKind::ConnectionRefused
            | io::ErrorKind::NotConnected => ClipboardError::ProviderUnavailable,
            _ => ClipboardError::TransportFailure,
        },
    }
}
