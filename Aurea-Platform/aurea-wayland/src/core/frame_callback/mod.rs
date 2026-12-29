// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wayland frame callback identity, staging and generation-scoped batches.

mod accounting;
mod batch;
mod manager;
mod registration;

pub(in crate::core) use accounting::{FrameCallbackAccounting, FrameCallbackReservation};
pub(in crate::core) use batch::FrameCallbackBatch;
pub(in crate::core) use manager::FrameCallbackManager;
pub(in crate::core) use registration::FrameCallbackRegistration;

mod completion;
pub(in crate::core) use completion::FrameCompletionCoordinator;
pub use completion::{FrameCompletion, FrameCompletionError, FrameSubmission};
