// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Worker isolato per la decodifica di sequenze animate.
//! #MaiSulThreadGrafico: il compositor riceve solo il risultato pronto.

use std::{
    error::Error,
    fmt,
    sync::mpsc::{self, Receiver, SyncSender, TrySendError},
    thread,
};

use crate::{
    AnimationFormat, DecodeError, DecodeLimits, DecodedAnimation, decode_animation,
};

/// Una richiesta in attesa, oltre a quella eventualmente in elaborazione.
pub const ANIMATION_DECODE_QUEUE_CAPACITY: usize = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimationWorkerError {
    QueueFull,
    WorkerStopped,
}

impl fmt::Display for AnimationWorkerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::QueueFull => "animated image decoding queue is full",
            Self::WorkerStopped => "animated image decoding worker has stopped",
        })
    }
}

impl Error for AnimationWorkerError {}

struct AnimationRequest {
    format: AnimationFormat,
    input: Vec<u8>,
    limits: DecodeLimits,
    response: SyncSender<Result<DecodedAnimation, DecodeError>>,
}

/// Endpoint non bloccante con coda limitata per decodifica APNG/GIF/WebP.
#[derive(Clone)]
pub struct AnimationDecodeWorker {
    sender: SyncSender<AnimationRequest>,
}

impl AnimationDecodeWorker {
    /// Avvia un worker dedicato: non usa il thread di rendering.
    pub fn new() -> std::io::Result<Self> {
        let (sender, receiver) = mpsc::sync_channel(ANIMATION_DECODE_QUEUE_CAPACITY);
        thread::Builder::new()
            .name("aurea-media-animation".to_owned())
            .spawn(move || worker_loop(receiver))?;

        Ok(Self { sender })
    }

    /// Accoda i byte compressi senza attendere spazio nella coda.
    pub fn try_submit(
        &self,
        format: AnimationFormat,
        input: Vec<u8>,
        limits: DecodeLimits,
    ) -> Result<Receiver<Result<DecodedAnimation, DecodeError>>, AnimationWorkerError> {
        if input.len() > limits.max_input_bytes() {
            let (response, receiver) = mpsc::sync_channel(1);
            let _ = response.send(Err(DecodeError::InputTooLarge));
            return Ok(receiver);
        }

        let (response, receiver) = mpsc::sync_channel(1);
        let request = AnimationRequest {
            format,
            input,
            limits,
            response,
        };

        self.sender.try_send(request).map_err(|error| match error {
            TrySendError::Full(_) => AnimationWorkerError::QueueFull,
            TrySendError::Disconnected(_) => AnimationWorkerError::WorkerStopped,
        })?;

        Ok(receiver)
    }
}

fn worker_loop(receiver: Receiver<AnimationRequest>) {
    while let Ok(request) = receiver.recv() {
        let result = decode_animation(request.format, &request.input, request.limits);
        let _ = request.response.send(result);
    }
}
