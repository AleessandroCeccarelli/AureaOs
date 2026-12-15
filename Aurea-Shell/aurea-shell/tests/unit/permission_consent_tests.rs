// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Shell/aurea-shell/src/permission_consent.rs.
use super::*;

    #[test]
    fn shell_controller_receives_only_bounded_pending_requests() {
        let (consent, shell) = ShellPermissionConsent::new();
        let (response, _answer) = mpsc::sync_channel(1);
        consent
            .queue
            .sender
            .try_send(PendingPermissionConsent {
                presentation: PermissionConsentPresentation {
                    request_id: 1,
                    application_id: "it.aurea.testapp".to_owned(),
                    capability: ApplicationCapability::ClipboardRead,
                    scope: PermissionScope::Session,
                    purpose: "Read the current clipboard selection".to_owned(),
                },
                response,
            })
            .unwrap();

        let received = shell.try_recv().unwrap();
        assert_eq!(received.presentation.request_id, 1);
        assert_eq!(received.presentation.application_id, "it.aurea.testapp");
        assert_eq!(
            received.presentation.capability,
            ApplicationCapability::ClipboardRead
        );
    }

    #[test]
    fn shell_decision_is_delivered_once_to_the_waiting_broker() {
        let (response, answer) = mpsc::sync_channel(1);
        let pending = PendingPermissionConsent {
            presentation: PermissionConsentPresentation {
                request_id: 2,
                application_id: "it.aurea.testapp".to_owned(),
                capability: ApplicationCapability::ClipboardWrite,
                scope: PermissionScope::Session,
                purpose: "Publish clipboard content".to_owned(),
            },
            response,
        };
        pending.respond(ConsentDecision::Approved).unwrap();
        assert_eq!(answer.try_recv(), Ok(ConsentDecision::Approved));
    }

    #[test]
    fn dropped_broker_receiver_rejects_late_shell_decision() {
        let (response, answer) = mpsc::sync_channel(1);
        let pending = PendingPermissionConsent {
            presentation: PermissionConsentPresentation {
                request_id: 3,
                application_id: "it.aurea.testapp".to_owned(),
                capability: ApplicationCapability::ClipboardRead,
                scope: PermissionScope::Session,
                purpose: "Read the current clipboard selection".to_owned(),
            },
            response,
        };
        drop(answer);
        assert_eq!(
            pending.respond(ConsentDecision::Approved),
            Err(ConsentDecision::Approved)
        );
    }
