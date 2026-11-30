// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Explicit KMS cleanup for native surfaces that have not been handed to Smithay.

use crate::drm::surfaces::DrmSurfaceManager;

use super::state::WaylandState;

/// Attempts every untransferred surface and returns successful removals separately
/// from failures, so a failed KMS disable always retains its surface and CRTC owner.
fn attempt_surface_cleanup(
    output_ids: impl IntoIterator<Item = crate::output::OutputId>,
    mut clear: impl FnMut(crate::output::OutputId) -> Result<(), String>,
) -> (Vec<crate::output::OutputId>, Vec<String>) {
    let mut cleared = Vec::new();
    let mut errors = Vec::new();

    for output_id in output_ids {
        match clear(output_id) {
            Ok(()) => cleared.push(output_id),
            Err(error) => errors.push(format!("output {output_id}: {error}")),
        }
    }

    (cleared, errors)
}

/// Disables all surfaces still owned by the pre-handoff registry.
///
/// Smithay presenters are not stored here and must be disabled through
/// `SmithayOutputRegistry` before this function is called.
pub(super) fn clear_manager(manager: &mut DrmSurfaceManager) -> Result<(), String> {
    let output_ids = manager.iter().map(|(id, _)| *id).collect::<Vec<_>>();
    let (cleared, errors) = attempt_surface_cleanup(output_ids, |output_id| {
        let surface = manager
            .get_mut(output_id)
            .ok_or_else(|| "surface disappeared during KMS cleanup".to_owned())?;
        surface
            .surface_mut()
            .clear()
            .map_err(|error| error.to_string())
    });

    for output_id in cleared {
        manager.remove(output_id);
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

/// Disables all untransferred surfaces on every active DRM device.
pub(super) fn clear_all(state: &mut WaylandState) -> Option<String> {
    let mut errors = Vec::new();

    for (node, manager) in state.drm_surfaces.iter_mut() {
        if let Err(error) = clear_manager(manager) {
            errors.push(format!("DRM device {node}: {error}"));
        }
    }

    if errors.is_empty() {
        None
    } else {
        Some(errors.join("; "))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::attempt_surface_cleanup;

    #[test]
    fn cleanup_attempts_every_surface_and_separates_successes_from_failures() {
        let calls = RefCell::new(Vec::new());
        let (cleared, errors) = attempt_surface_cleanup([1, 2, 3], |id| {
            calls.borrow_mut().push(id);
            if id == 2 {
                Err("KMS disable failed".to_owned())
            } else {
                Ok(())
            }
        });

        assert_eq!(*calls.borrow(), vec![1, 2, 3]);
        assert_eq!(cleared, vec![1, 3]);
        assert_eq!(errors, vec!["output 2: KMS disable failed"]);
    }

    #[test]
    fn cleanup_of_empty_surface_set_is_successful() {
        let (cleared, errors) = attempt_surface_cleanup([], |_| Ok(()));
        assert!(cleared.is_empty());
        assert!(errors.is_empty());
    }
}
