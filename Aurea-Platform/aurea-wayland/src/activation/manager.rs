// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! The state shared by the protocol and the compositor-facing API.

use std::time::Instant;

use crate::WaylandClientId;

use super::{
    input_proof::UserInputProof,
    record::{ActivationOrigin, ActivationTokenRecord},
    request::{ActivationRequest, ActivationRequestQueue},
    store::{ActivationTokenStore, IssueError},
};

#[derive(Debug, Default)]
pub(crate) struct ActivationManager {
    global_created: bool,
    tokens: ActivationTokenStore,
    input: UserInputProof,
    requests: ActivationRequestQueue,
}

impl ActivationManager {
    pub fn is_global_created(&self) -> bool {
        self.global_created
    }

    pub fn mark_global_created(&mut self) {
        self.global_created = true;
    }

    pub fn issue_for_compositor(&mut self, app_id: Option<String>) -> Result<String, IssueError> {
        let now = Instant::now();
        self.tokens.issue(
            ActivationTokenRecord {
                origin: ActivationOrigin::Compositor,
                app_id,
                origin_surface: None,
                trusted: true,
                issued_at: now,
            },
            now,
        )
    }

    /// Issues a client token. It is trusted only when `serial` is one the
    /// seat recently sent to that client.
    pub fn issue_for_client(
        &mut self,
        client: &WaylandClientId,
        serial: Option<u32>,
        app_id: Option<String>,
        origin_surface: Option<crate::WaylandSurfaceId>,
    ) -> Result<String, IssueError> {
        let now = Instant::now();
        let trusted = serial.is_some_and(|serial| self.input.verify(client, serial, now));
        self.tokens.issue(
            ActivationTokenRecord {
                origin: ActivationOrigin::Client(client.clone()),
                app_id,
                origin_surface,
                trusted,
                issued_at: now,
            },
            now,
        )
    }

    /// Redeems `token` for `surface`; unknown or expired tokens are ignored,
    /// as the protocol requires.
    pub fn redeem(&mut self, token: &str, surface: crate::WaylandSurfaceId) {
        if let Some(record) = self.tokens.redeem(token, Instant::now()) {
            self.requests.push(ActivationRequest {
                surface,
                app_id: record.app_id,
                origin: record.origin,
                trusted: record.trusted,
            });
        }
    }

    pub fn record_input_serial(&mut self, client: &WaylandClientId, serial: u32) {
        self.input.record(client, serial, Instant::now());
    }

    /// Whether `serial` is a key or button press recently sent to `client`.
    pub fn has_recent_input_serial(&self, client: &WaylandClientId, serial: u32) -> bool {
        self.input.verify(client, serial, Instant::now())
    }

    pub fn take_requests(&mut self) -> Vec<ActivationRequest> {
        self.requests.drain()
    }

    pub fn reconcile_client(&mut self, client: &WaylandClientId) {
        self.tokens.forget_client(client);
        self.input.forget_client(client);
    }
}
