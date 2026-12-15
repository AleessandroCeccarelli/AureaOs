// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/drm/output_registry/mod.rs.
use super::disable_presenters;

    #[derive(Debug)]
    struct MockPresenter {
        disabled: bool,
        fail_disable: bool,
    }

    #[test]
    fn disable_failure_is_reported_without_releasing_any_presenter_owner() {
        let mut presenters = [
            (
                1,
                MockPresenter {
                    disabled: false,
                    fail_disable: false,
                },
            ),
            (
                2,
                MockPresenter {
                    disabled: false,
                    fail_disable: true,
                },
            ),
        ];

        let result = disable_presenters(
            presenters
                .iter_mut()
                .map(|(output_id, presenter)| (*output_id, presenter)),
            |presenter| {
                if presenter.fail_disable {
                    Err("injected KMS disable failure".into())
                } else {
                    presenter.disabled = true;
                    Ok(())
                }
            },
        );

        assert_eq!(result, Err("output 2: injected KMS disable failure".into()));
        assert_eq!(presenters.len(), 2);
        assert!(presenters[0].1.disabled);
        assert!(!presenters[1].1.disabled);
    }
