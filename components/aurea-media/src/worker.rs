// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Single-threaded, bounded image decoding worker.

use std::{
    error::Error,
    fmt,
    sync::mpsc::{self, Receiver, SyncSender, TrySendError},
    thread,
};

use crate::{DecodeError, DecodeLimits, DecodedImage, ImageFormat, decode, decode_sticker};

/// At most one request may wait while the worker processes another request.
pub const DECODE_QUEUE_CAPACITY: usize = 1;

/// Errors returned when a decode request cannot be queued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeWorkerError {
    QueueFull,
    WorkerStopped,
}

impl fmt::Display for DecodeWorkerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::QueueFull => "image decoding queue is full",
            Self::WorkerStopped => "image decoding worker has stopped",
        })
    }
}

impl Error for DecodeWorkerError {}

struct DecodeRequest {
    format: ImageFormat,
    input: Vec<u8>,
    limits: DecodeLimits,
    sticker_only: bool,
    response: SyncSender<Result<DecodedImage, DecodeError>>,
}

/// A bounded decoder endpoint. Submission never waits for queue capacity.
#[derive(Clone)]
pub struct DecodeWorker {
    sender: SyncSender<DecodeRequest>,
}

impl DecodeWorker {
    /// Starts one named worker with a one-request waiting queue.
    pub fn new() -> std::io::Result<Self> {
        let (sender, receiver) = mpsc::sync_channel(DECODE_QUEUE_CAPACITY);
        thread::Builder::new()
            .name("aurea-media-decode".to_owned())
            .spawn(move || worker_loop(receiver))?;

        Ok(Self { sender })
    }

    /// Queues owned compressed bytes and returns a receiver for the decode result.
    ///
    /// This method is non-blocking. It rejects oversized input before placing
    /// the request in the bounded queue, so queued memory is also bounded.
    pub fn try_submit(
        &self,
        format: ImageFormat,
        input: Vec<u8>,
        limits: DecodeLimits,
    ) -> Result<Receiver<Result<DecodedImage, DecodeError>>, DecodeWorkerError> {
        self.submit(format, input, limits, false)
    }

    /// Queues a static PNG/WebP sticker decode on the same bounded worker.
    ///
    /// Animated PNG and animated WebP are rejected by the sticker decoder;
    /// use AnimationDecodeWorker when playback is intended.
    pub fn try_submit_sticker(
        &self,
        format: ImageFormat,
        input: Vec<u8>,
        limits: DecodeLimits,
    ) -> Result<Receiver<Result<DecodedImage, DecodeError>>, DecodeWorkerError> {
        self.submit(format, input, limits, true)
    }

    fn submit(
        &self,
        format: ImageFormat,
        input: Vec<u8>,
        limits: DecodeLimits,
        sticker_only: bool,
    ) -> Result<Receiver<Result<DecodedImage, DecodeError>>, DecodeWorkerError> {
        if input.len() > limits.max_input_bytes() {
            let (response, receiver) = mpsc::sync_channel(1);
            let _ = response.send(Err(DecodeError::InputTooLarge));
            return Ok(receiver);
        }

        let (response, receiver) = mpsc::sync_channel(1);
        let request = DecodeRequest {
            format,
            input,
            limits,
            sticker_only,
            response,
        };

        self.sender.try_send(request).map_err(|error| match error {
            TrySendError::Full(_) => DecodeWorkerError::QueueFull,
            TrySendError::Disconnected(_) => DecodeWorkerError::WorkerStopped,
        })?;

        Ok(receiver)
    }
}

fn worker_loop(receiver: Receiver<DecodeRequest>) {
    while let Ok(request) = receiver.recv() {
        let result = if request.sticker_only {
            decode_sticker(request.format, &request.input, request.limits)
        } else {
            decode(request.format, &request.input, request.limits)
        };
        let _ = request.response.send(result);
    }
}

#[cfg(test)]
#[path = "../tests/unit/worker.rs"]
mod tests;
