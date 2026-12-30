// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Kernel event decoding, token identity and completion routing.

mod kernel;
mod multi_crtc;
mod router;
mod token;

pub use kernel::{
    KmsEventDecodeError, KmsEventReadError, KmsKernelEvent, create_event_source,
    decode_kernel_events,
    receive_kernel_events,
};
pub use multi_crtc::{
    KmsMultiCrtcPageFlipProgress, KmsMultiCrtcPageFlipRouter, KmsMultiCrtcRouteError,
};
pub use router::{
    KmsPendingSubmission, KmsTokenPageFlipCompletion, KmsTokenPageFlipRouter, KmsTokenRouteError,
};
pub use token::{KmsSubmissionToken, KmsSubmissionTokenAllocator, KmsSubmissionTokenExhausted};
