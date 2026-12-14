// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Application permission consent handoff owned by the Shell runtime.

use super::*;

const MAX_PENDING_SHELL_CONSENTS: usize = 16;

impl ShellRuntime {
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::permission_consent::ShellPermissionConsent;

    #[test]
    fn shell_runtime_exposes_only_the_matching_pending_consent() {
        let (consent, controller) = ShellPermissionConsent::new();
        let mut runtime = ShellRuntime::new();
        runtime.attach_permission_consent(controller);
        let presentation =
            aurea_desktop_api::desktop_interaction::PermissionConsentController::default();
        runtime.permission_consent_presentation = Some(presentation.clone());

        let answer = consent.enqueue_test_request(
            crate::permission_consent::PermissionConsentPresentation {
                request_id: 44,
                application_id: "it.aurea.terminal".to_owned(),
                capability: aurea_desktop_api::application::ApplicationCapability::ClipboardRead,
                scope: aurea_desktop_api::application::PermissionScope::Session,
                purpose: "Read the current clipboard selection".to_owned(),
            },
        );

        runtime.poll_permission_consents();
        assert!(
            runtime
                .respond_to_permission_consent(
                    43,
                    aurea_desktop_api::application::ConsentDecision::Approved,
                )
                .is_err()
        );
        assert_eq!(runtime.pending_permission_consents().len(), 1);
        let pending = runtime.pending_permission_consents();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].request_id, 44);
        let second_answer = consent.enqueue_test_request(
            crate::permission_consent::PermissionConsentPresentation {
                request_id: 45,
                application_id: "it.aurea.files".to_owned(),
                capability: aurea_desktop_api::application::ApplicationCapability::ClipboardWrite,
                scope: aurea_desktop_api::application::PermissionScope::Session,
                purpose: "Publish selected content".to_owned(),
            },
        );
        runtime.poll_permission_consents();
        assert_eq!(runtime.pending_permission_consents().len(), 2);
        assert!(
            runtime
                .respond_to_permission_consent(
                    45,
                    aurea_desktop_api::application::ConsentDecision::Approved,
                )
                .is_err()
        );
        assert_eq!(runtime.pending_permission_consents()[0].request_id, 44);
        runtime.publish_permission_consent_presentation();
        assert_eq!(presentation.snapshot().unwrap().request_id, 44);

        runtime
            .respond_to_permission_consent(
                44,
                aurea_desktop_api::application::ConsentDecision::Approved,
            )
            .unwrap();
        assert_eq!(
            answer.try_recv(),
            Ok(aurea_desktop_api::application::ConsentDecision::Approved)
        );
        let next = runtime.pending_permission_consents();
        assert_eq!(next.len(), 1);
        assert_eq!(next[0].request_id, 45);
        runtime.publish_permission_consent_presentation();
        assert_eq!(presentation.snapshot().unwrap().request_id, 45);
        runtime
            .respond_to_permission_consent(
                45,
                aurea_desktop_api::application::ConsentDecision::Denied,
            )
            .unwrap();
        assert_eq!(
            second_answer.try_recv(),
            Ok(aurea_desktop_api::application::ConsentDecision::Denied)
        );
        assert!(runtime.pending_permission_consents().is_empty());
        runtime.publish_permission_consent_presentation();
        assert!(presentation.snapshot().is_none());
    }
}
