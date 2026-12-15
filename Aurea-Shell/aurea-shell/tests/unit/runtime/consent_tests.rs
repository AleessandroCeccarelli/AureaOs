// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Shell/aurea-shell/src/runtime/consent.rs.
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
