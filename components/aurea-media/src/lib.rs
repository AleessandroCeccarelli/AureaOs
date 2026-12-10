// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Backend-independent image decoding contracts for AureaOS.
//! Native codec integration is private; this crate owns no GPU resources.

mod animation;
mod animation_worker;
mod decoder;
mod error;
mod heif;
mod jpeg;
mod limits;
mod raster;
mod worker;

pub use animation::{
    AnimationFormat, DecodedAnimation, DecodedFrame, MAX_ANIMATION_FRAMES, decode_animation,
};
pub use animation_worker::{
    ANIMATION_DECODE_QUEUE_CAPACITY, AnimationDecodeWorker, AnimationWorkerError,
};
pub use decoder::{DecodedImage, ImageFormat, PixelFormat, decode, decode_sticker};
pub use error::DecodeError;
pub use heif::detect_container_format as detect_heif_format;
pub use limits::{DEFAULT_DECODE_LIMITS, DecodeLimits};
pub use worker::{DECODE_QUEUE_CAPACITY, DecodeWorker, DecodeWorkerError};
