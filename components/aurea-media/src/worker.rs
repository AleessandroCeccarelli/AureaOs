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

use crate::{DecodeError, DecodeLimits, DecodedImage, ImageFormat, decode};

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
        let result = decode(request.format, &request.input, request.limits);
        let _ = request.response.send(result);
    }
}


#[cfg(test)]
mod tests {
    use super::{DecodeWorker, DECODE_QUEUE_CAPACITY};
    use crate::{DecodeError, DecodeLimits, ImageFormat};

    fn png_1x1() -> Vec<u8> {
        use image::{DynamicImage, ImageBuffer, Rgba};
        let image = DynamicImage::ImageRgba8(ImageBuffer::from_pixel(
            1,
            1,
            Rgba([90, 80, 70, 255]),
        ));
        let mut encoded = std::io::Cursor::new(Vec::new());
        image.write_to(&mut encoded, image::ImageFormat::Png).unwrap();
        encoded.into_inner()
    }

    #[test]
    fn worker_queue_has_one_waiting_request_by_contract() {
        assert_eq!(DECODE_QUEUE_CAPACITY, 1);
    }

    #[test]
    fn oversized_request_returns_an_input_limit_error_without_queueing() {
        let worker = DecodeWorker::new().unwrap();
        let receiver = worker.try_submit(
            ImageFormat::Png,
            vec![0; 5],
            DecodeLimits::new(4, 16, 256, 1024),
        ).unwrap();

        assert_eq!(receiver.recv().unwrap(), Err(DecodeError::InputTooLarge));
    }

    #[test]
    fn worker_returns_decode_errors_through_the_request_receiver() {
        let worker = DecodeWorker::new().unwrap();
        let receiver = worker.try_submit(
            ImageFormat::Png,
            b"not a PNG".to_vec(),
            DecodeLimits::default(),
        ).unwrap();

        assert_eq!(receiver.recv().unwrap(), Err(DecodeError::InvalidImage));
    }

    #[test]
    fn worker_decodes_owned_input_and_returns_rgba_image() {
        let worker = DecodeWorker::new().unwrap();
        let receiver = worker.try_submit(
            ImageFormat::Png,
            png_1x1(),
            DecodeLimits::default(),
        ).unwrap();

        let decoded = receiver.recv().unwrap().unwrap();
        assert_eq!((decoded.width(), decoded.height()), (1, 1));
        assert_eq!(decoded.pixels(), &[90, 80, 70, 255]);
    }

    #[test]
    fn cloned_worker_handles_share_the_same_service_endpoint() {
        let worker = DecodeWorker::new().unwrap();
        let second_handle = worker.clone();
        let first = worker.try_submit(
            ImageFormat::Png,
            png_1x1(),
            DecodeLimits::default(),
        ).unwrap();
        let second = second_handle.try_submit(
            ImageFormat::Png,
            png_1x1(),
            DecodeLimits::default(),
        );

        assert!(first.recv().unwrap().is_ok());
        // The second submission may be queued or rejected if the single-slot
        // waiting queue is momentarily occupied; either outcome is bounded.
        if let Ok(receiver) = second {
            assert!(receiver.recv().unwrap().is_ok());
        } else {
            assert_eq!(second.unwrap_err(), super::DecodeWorkerError::QueueFull);
        }
    }
}
