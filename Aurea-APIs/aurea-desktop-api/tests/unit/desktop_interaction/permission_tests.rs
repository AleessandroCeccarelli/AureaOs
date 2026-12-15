// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/desktop_interaction/permission.rs.
use super::*;

    #[test]
    fn projection_revision_changes_only_when_the_published_request_changes() {
        let controller = PermissionConsentController::default();
        let initial = controller.revision();
        let request = PermissionConsentPresentation {
            request_id: 8,
            application_id: "it.aurea.example".to_owned(),
            capability: ApplicationCapability::ClipboardRead,
            scope: PermissionScope::Session,
            purpose: "Read the selected text".to_owned(),
        };

        controller.set(Some(request.clone()));
        let published = controller.revision();
        assert_eq!(published, initial + 1);
        controller.set(Some(request));
        assert_eq!(controller.revision(), published);
        controller.set(None);
        assert_eq!(controller.revision(), published + 1);
    }

    #[test]
    fn projection_publishes_and_clears_one_request() {
        let controller = PermissionConsentController::default();
        let request = PermissionConsentPresentation {
            request_id: 7,
            application_id: "it.aurea.example".to_owned(),
            capability: ApplicationCapability::ClipboardRead,
            scope: PermissionScope::Session,
            purpose: "Read the selected text".to_owned(),
        };

        controller.set(Some(request.clone()));
        assert_eq!(controller.snapshot(), Some(request));
        controller.set(None);
        assert_eq!(controller.snapshot(), None);
    }
