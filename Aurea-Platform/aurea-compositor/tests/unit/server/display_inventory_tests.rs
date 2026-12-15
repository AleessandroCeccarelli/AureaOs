// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/server/display_inventory.rs.
use super::*;
    use crate::output::{DisplayOutput, OutputMode};
    use aurea_desktop_api::display::DisplayManager;

    fn registry(id: OutputId, name: &str) -> OutputRegistry {
        let mode = OutputMode::new(1920, 1080, 60_000).unwrap();
        let output = DisplayOutput::new(id, name, vec![mode], mode, 1).unwrap();
        let mut registry = OutputRegistry::new();
        assert!(registry.register(output));
        registry
    }

    #[test]
    fn publishes_physical_size_from_discovered_output() {
        let mode = OutputMode::new(1920, 1080, 60_000).unwrap();
        let mut output = DisplayOutput::new(10, "DP-1", vec![mode], mode, 1).unwrap();
        output.set_physical_size_mm(Some((600, 340)));
        let mut registry = OutputRegistry::new();
        assert!(registry.register(output));

        let mut inventory = DisplayInventory::new();
        inventory.reconcile(&registry).unwrap();

        assert_eq!(
            inventory.snapshot()[0].capabilities.physical_size,
            Some(DisplayPhysicalSize {
                width_mm: 600,
                height_mm: 340,
            })
        );
    }

    #[test]
    fn assigns_runtime_ids_without_reusing_output_ids() {
        let mut inventory = DisplayInventory::new();
        inventory.reconcile(&registry(0x1000_0002, "DP-1")).unwrap();
        let id = inventory.display_id(0x1000_0002).unwrap();
        assert_eq!(inventory.output_id(id), Some(0x1000_0002));
        assert_ne!(id.0, 0x1000_0002);
    }

    #[test]
    fn preserves_retained_ids_and_allocates_fresh_ids() {
        let mut inventory = DisplayInventory::new();
        let first = registry(10, "DP-1");
        inventory.reconcile(&first).unwrap();
        let original = inventory.display_id(10).unwrap();
        let mut next = first.clone();
        let mode = OutputMode::new(1280, 720, 60_000).unwrap();
        assert!(next.register(DisplayOutput::new(20, "HDMI-A-1", vec![mode], mode, 1).unwrap()));
        inventory.reconcile(&next).unwrap();
        assert_eq!(inventory.display_id(10), Some(original));
        assert_ne!(inventory.display_id(20), Some(original));
    }

    #[test]
    fn failed_reconciliation_does_not_mutate_inventory_or_publish_events() {
        let mut inventory = DisplayInventory::new();
        let initial = registry(10, "DP-1");
        inventory.reconcile(&initial).unwrap();
        let original = inventory.snapshot();
        let receiver = inventory.subscribe();

        // Force identifier allocation to fail after the retained output has
        // been examined and before the newly discovered output can be added.
        inventory.next_id = u128::MAX;
        let mut changed = initial;
        let mode = OutputMode::new(1280, 720, 60_000).unwrap();
        assert!(changed.register(DisplayOutput::new(20, "HDMI-A-1", vec![mode], mode, 1).unwrap()));

        assert_eq!(
            inventory.reconcile(&changed),
            Err("Display runtime identifier space exhausted")
        );
        assert_eq!(inventory.snapshot(), original);
        assert!(receiver.try_recv().is_err());
    }

    #[test]
    fn rejects_unrepresentable_scale_before_candidate_commit() {
        let mode = OutputMode::new(1920, 1080, 60_000).unwrap();
        let mut registry = OutputRegistry::new();
        assert!(registry.register(DisplayOutput::new(10, "DP-1", vec![mode], mode, 5).unwrap()));

        let inventory = DisplayInventory::new();
        assert_eq!(
            inventory.validate_reconcile(&registry),
            Err("Compositor output scale is outside the public display API range")
        );
    }

    #[test]
    fn manager_snapshot_and_mapping_follow_authoritative_output_layout() {
        let mode = OutputMode::new(1920, 1080, 60_000).unwrap();
        let output = DisplayOutput::new(10, "DP-1", vec![mode], mode, 1).unwrap();
        let mut manager = OutputManager::new();
        manager.register(output, (-1920, 48)).unwrap();

        let mut inventory = DisplayInventory::new();
        let manager_handle = inventory.manager_handle({
            let (handle, _receiver) = super::super::display_configuration::request_channel();
            handle
        });
        let events = manager_handle.subscribe();

        inventory.reconcile_manager(&manager).unwrap();

        let snapshot = manager_handle.snapshot();
        assert_eq!(snapshot.displays.len(), 1);
        assert_eq!(snapshot.configuration.outputs.len(), 1);
        assert_eq!(
            snapshot.configuration.outputs[0].mode,
            Some(DisplayMode::new(1920, 1080, 60_000).unwrap())
        );
        let placement = snapshot.configuration.layout.placements[0];
        assert_eq!(placement.position, DisplayPosition::new(-1920, 48));
        assert!(placement.enabled);
        assert_eq!(inventory.output_id(placement.display), Some(10));
        assert!(matches!(events.try_recv(), Ok(DisplayEvent::Connected(_))));
    }

    #[test]
    fn preserves_selected_primary_display_during_reconciliation() {
        let mode = OutputMode::new(1920, 1080, 60_000).unwrap();
        let mut manager = OutputManager::new();
        manager
            .register(
                DisplayOutput::new(10, "DP-1", vec![mode], mode, 1).unwrap(),
                (0, 0),
            )
            .unwrap();
        manager
            .register(
                DisplayOutput::new(20, "HDMI-A-1", vec![mode], mode, 1).unwrap(),
                (1920, 0),
            )
            .unwrap();

        let mut inventory = DisplayInventory::new();
        let handle = inventory.manager_handle({
            let (handle, _receiver) = super::super::display_configuration::request_channel();
            handle
        });
        inventory.reconcile_manager(&manager).unwrap();

        let second_display = inventory.display_id(20).unwrap();
        inventory
            .manager_snapshot
            .write()
            .unwrap()
            .configuration
            .layout
            .primary_display = Some(second_display);
        inventory.reconcile_manager(&manager).unwrap();

        assert_eq!(
            handle.snapshot().configuration.layout.primary_display,
            Some(second_display)
        );
    }

    #[test]
    fn emits_disconnect_and_removes_mapping() {
        let mut inventory = DisplayInventory::new();
        let receiver = inventory.subscribe();
        inventory.reconcile(&registry(10, "DP-1")).unwrap();
        let id = match receiver.try_recv().unwrap() {
            DisplayEvent::Connected(display) => display.id,
            event => panic!("unexpected event: {event:?}"),
        };
        inventory.reconcile(&OutputRegistry::new()).unwrap();
        assert_eq!(inventory.output_id(id), None);
        assert!(
            matches!(receiver.try_recv(), Ok(DisplayEvent::Disconnected(found)) if found == id)
        );
    }
