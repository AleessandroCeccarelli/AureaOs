// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/render/shm_surface.rs.
use super::*;

    #[test]
    fn snapshot_state_starts_empty() {
        let state = SurfaceShmBufferState::default();
        assert!(state.snapshot().is_none());
    }

    #[test]
    fn replacing_with_snapshot_advances_revision_without_copying_pixels() {
        let state = SurfaceShmBufferState::default();
        let pixels = vec![0x10, 0x20, 0x30, 0xff];
        let snapshot = ShmBufferSnapshot::from_rgba8(1, 1, pixels).unwrap();

        state.replace(Some(snapshot));
        let (revision, first) = state.snapshot_with_revision().unwrap();
        let second = state.snapshot().unwrap();

        assert_eq!(revision, 1);
        assert!(Arc::ptr_eq(&first, &second));
    }

    #[test]
    fn removing_snapshot_advances_revision_and_invalidates_pixels() {
        let state = SurfaceShmBufferState::default();
        state.replace(Some(
            ShmBufferSnapshot::from_rgba8(1, 1, vec![0, 0, 0, 0]).unwrap(),
        ));
        state.replace(None);

        assert!(state.snapshot().is_none());
        assert_eq!(state.state.lock().unwrap().revision, 2);
    }
