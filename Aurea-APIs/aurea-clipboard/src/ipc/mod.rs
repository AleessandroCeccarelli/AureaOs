// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard IPC
// Copyright (C) 2026 Alessandro Ceccarelli

//! Local application transport contracts for the Clipboard service.
//!
//! The protocol is deliberately transport-only. The server derives caller
//! identity from the accepted socket, resolves it through the trusted Unix
//! caller resolver and authorizes each operation before touching the provider.
//! The client SDK is synchronous and must be used from worker threads.

mod application;
mod application_sessions;
mod client;
mod handler;
mod payload;
mod process_liveness;
mod protocol;
mod runtime;
mod server;

pub use protocol::{
    CLIPBOARD_HEADER_BYTES, CLIPBOARD_MAX_CONTROL_BYTES, CLIPBOARD_MAX_FRAME_BYTES,
    CLIPBOARD_PROTOCOL_VERSION, ClipboardFrameHeader, ClipboardOperation, ClipboardProtocolError,
    decode_header, encode_header,
};

pub use payload::{ClipboardIpcRequest, ClipboardPayloadError, decode_request};

pub use runtime::ClipboardIpcRuntime;

pub use server::{
    ClipboardIpcHandlerError, ClipboardIpcRequestHandler, ClipboardIpcResponse, ClipboardIpcServer,
};

pub use handler::SystemClipboardIpcHandler;

pub use application::{UnixClipboardApplication, session_application_context};
pub use client::{ClipboardIpcClient, ClipboardIpcClientError};
