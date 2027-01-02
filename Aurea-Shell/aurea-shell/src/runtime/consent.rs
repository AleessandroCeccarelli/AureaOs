// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Application permission consent handoff owned by the Shell runtime.

use super::*;

const MAX_PENDING_SHELL_CONSENTS: usize = 16;

impl ShellRuntime {
    /// Installs the one session-wide broker used by all protected services.
    pub fn attach_permission_broker(
        &mut self,
        broker: Arc<dyn aurea_desktop_api::application::PermissionBroker>,
    ) {
        self.permission_broker = Some(broker);
    }

    /// Returns a handle to the session-wide broker without creating a new one.
    pub fn permission_broker(
        &self,
    ) -> Option<Arc<dyn aurea_desktop_api::application::PermissionBroker>> {
        self.permission_broker.clone()
    }

    /// Installs the privileged permission lifecycle handle for trusted Shell code.
    /// This authority is never exposed through application-facing IPC.
    pub fn attach_permission_administration(
        &mut self,
        administration: Arc<dyn aurea_desktop_api::application::PermissionBrokerAdministration>,
        session_id: String,
    ) {
        self.permission_administration = Some(administration);
        self.permission_session_id = Some(session_id);
    }

    /// Removes temporary grants bound to this Shell's verified logind session.
    pub fn end_permission_session(&self) -> Result<u64, String> {
        let administration = self.permission_administration.as_ref()
            .ok_or_else(|| "permission administration is unavailable".to_owned())?;
        let session_id = self.permission_session_id.as_deref()
            .ok_or_else(|| "verified permission session identity is unavailable".to_owned())?;
        administration.end_session(session_id)
            .map_err(|error| format!("permission session cleanup failed: {error:?}"))
    }


    /// Publishes the active permission request to the compositor-owned modal.
    pub fn attach_permission_consent_presentation_controller(
        &mut self,
        controller: aurea_desktop_api::desktop_interaction::PermissionConsentController,
    ) {
        self.permission_consent_presentation = Some(controller);
        self.publish_permission_consent_presentation();
    }

    /// Attaches the trusted endpoint paired with the broker's consent adapter.
    pub fn attach_permission_consent(
        &mut self,
        controller: crate::permission_consent::PermissionConsentController,
    ) {
        self.permission_consent = Some(controller);
    }

    /// Installs the broker-facing adapter and its paired Shell queue endpoint.
    pub fn attach_permission_consent_adapter(
        &mut self,
        adapter: crate::permission_consent::ShellPermissionConsent,
        controller: crate::permission_consent::PermissionConsentController,
    ) {
        self.permission_consent_adapter = Some(adapter);
        self.permission_consent = Some(controller);
    }

    /// Returns the broker adapter retained for this session.
    pub fn permission_consent_adapter(
        &self,
    ) -> Option<crate::permission_consent::ShellPermissionConsent> {
        self.permission_consent_adapter.clone()
    }

    /// Returns the sanitized requests awaiting an explicit user decision.
    pub fn pending_permission_consents(
        &self,
    ) -> Vec<crate::permission_consent::PermissionConsentPresentation> {
        self.pending_permission_consents
            .iter()
            .map(|request| request.presentation.clone())
            .collect()
    }

    /// Resolves one request selected by the trusted Shell consent surface.
    pub fn respond_to_permission_consent(
        &mut self,
        request_id: u64,
        decision: aurea_desktop_api::application::ConsentDecision,
    ) -> Result<(), String> {
        if !self
            .pending_permission_consents
            .front()
            .is_some_and(|request| request.presentation.request_id == request_id)
        {
            return Err("The application permission request is not the active prompt".to_owned());
        }
        let request = self
            .pending_permission_consents
            .pop_front()
            .expect("active consent was checked");
        request
            .respond(decision)
            .map_err(|_| "The application permission request has already expired".to_owned())
    }

    /// Publishes the first queued request as an immutable compositor snapshot.
    /// The Shell remains authoritative; the compositor receives display data only.
    pub(super) fn publish_permission_consent_presentation(&self) {
        let Some(controller) = self.permission_consent_presentation.as_ref() else {
            return;
        };
        controller.set(
            self.pending_permission_consents
                .front()
                .map(|request| request.presentation.clone()),
        );
    }

    pub(super) fn poll_permission_consents(&mut self) {
        // The broker has its own bounded response wait. Expired requests must
        // disappear from the visible Shell queue as well; otherwise a stale
        // prompt can remain at the head and block later requests even though
        // its broker-side receiver has already timed out.
        self.pending_permission_consents
            .retain(|request| !request.is_expired());

        let Some(controller) = self.permission_consent.as_ref() else {
            return;
        };
        while self.pending_permission_consents.len() < MAX_PENDING_SHELL_CONSENTS {
            match controller.try_recv() {
                Ok(request) => self.pending_permission_consents.push_back(request),
                Err(std::sync::mpsc::TryRecvError::Empty)
                | Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
            }
        }

        // Requests can expire while waiting behind another visible prompt.
        // Dropping their response senders makes late approvals impossible.
        self.pending_permission_consents
            .retain(|request| !request.is_expired());
    }
}

#[cfg(test)]
#[path = "../../tests/unit/runtime/consent_tests.rs"]
mod tests;
