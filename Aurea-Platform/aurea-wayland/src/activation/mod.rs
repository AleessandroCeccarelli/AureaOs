// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! xdg_activation_v1: how one client asks for another toplevel to be raised.
//!
//! A token is issued once, redeemed once and expires quickly. Two kinds exist:
//!
//! - **compositor tokens** (`WaylandCoreState::issue_activation_token`): the
//!   shell asks for one when the user clicks a notification and hands it to
//!   the application; they are trusted.
//! - **client tokens** (`xdg_activation_token_v1.commit`): trusted only when
//!   the client proves a recent user input with a serial this server issued.
//!
//! The Wayland layer never focuses anything. A redeemed token becomes an
//! [`ActivationRequest`]; the window policy decides what to do with it,
//! using `trusted` to tell a real activation from a request for attention.
//!
//! Each file owns one responsibility:
//!
//! - `limits`: lifetimes and budgets
//! - `secret`: unguessable token strings
//! - `record`: what a token remembers
//! - `store`: issuing, redeeming, expiring, per-client budgets
//! - `input_proof`: recent input serials a client may cite
//! - `request`: what a redeemed token asks for, and its bounded queue
//! - `pending`: the half-built token of one `xdg_activation_token_v1`
//! - `manager`: the state shared by the protocol and the compositor API
//! - `dispatch`: the protocol requests

mod dispatch;
mod input_proof;
mod limits;
mod manager;
mod pending;
mod record;
mod request;
mod secret;
mod store;

pub use input_proof::UserInputProof;
pub use limits::{
    MAX_ACTIVATION_APP_ID_BYTES, MAX_ACTIVATION_REQUESTS, MAX_ACTIVATION_TOKENS,
    MAX_ACTIVATION_TOKENS_PER_CLIENT, MAX_INPUT_SERIALS_PER_CLIENT,
};
pub use record::{ActivationOrigin, ActivationTokenRecord};
pub use request::{ActivationRequest, ActivationRequestQueue};
pub use secret::generate_token_secret;
pub use store::{ActivationTokenStore, IssueError};

pub(crate) use manager::ActivationManager;

/// Highest xdg_activation_v1 version implemented.
pub const AUREA_XDG_ACTIVATION_VERSION: u32 = 1;
