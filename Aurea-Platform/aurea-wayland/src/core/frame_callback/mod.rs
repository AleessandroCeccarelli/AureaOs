// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wayland frame callback identity, staging and generation-scoped batches.

mod batch;
mod manager;
mod registration;

pub(in crate::core) use batch::FrameCallbackBatch;
pub(in crate::core) use manager::{FrameCallbackManager, MAX_PENDING_FRAME_CALLBACKS};
pub(in crate::core) use registration::FrameCallbackRegistration;

mod completion;
pub use completion::{FrameCompletion, FrameCompletionError, FrameSubmission};
pub(in crate::core) use completion::{FrameCompletionCoordinator, FrameSubmission, RejectedFrameCallbackBatch};
