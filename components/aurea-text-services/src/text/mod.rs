// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Text Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Provider-independent text request validation and outcomes.

pub use aurea_desktop_api::text_services::{
    MAX_PENDING_TEXT_INSERTIONS, MAX_TEXT_INSERTION_BYTES, TextInputAvailability,
    TextInsertionCommand, TextInsertionController, TextInsertionError, TextInsertionOutcome,
    TextInsertionReceiver, TextInsertionRequest, TextInsertionResponse, TextTargetGeneration,
    text_insertion_channel,
};
