// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Asynchronous display-configuration transaction primitives.

mod transaction;

use std::{
    io,
    sync::mpsc::{self, Receiver, Sender},
};

use super::state::WaylandState;

pub(super) use transaction::PendingDisplayConfiguration;

/// Cloneable entry point for submitting display changes to the running compositor.
#[derive(Clone)]
pub struct DisplayConfigurationHandle {
    sender: Sender<DisplayConfigurationRequest>,
}

pub(super) struct DisplayConfigurationRequest {
    pub configurations: Vec<(
        crate::output::OutputId,
        crate::output::manager::OutputConfiguration,
    )>,
    pub completion: Sender<Result<(), String>>,
}

impl DisplayConfigurationHandle {
    /// Queues a configuration batch and returns a receiver for its final result.
    pub fn submit(
        &self,
        configurations: Vec<(
            crate::output::OutputId,
            crate::output::manager::OutputConfiguration,
        )>,
    ) -> Result<Receiver<Result<(), String>>, String> {
        if configurations.is_empty() {
            return Err("display configuration batch is empty".to_owned());
        }
        let (completion, result) = mpsc::channel();
        self.sender
            .send(DisplayConfigurationRequest {
                configurations,
                completion,
            })
            .map_err(|_| "AureaOS display configuration queue is unavailable".to_owned())?;
        Ok(result)
    }
}

pub(super) fn request_channel() -> (
    DisplayConfigurationHandle,
    Receiver<DisplayConfigurationRequest>,
) {
    let (sender, receiver) = mpsc::channel();
    (DisplayConfigurationHandle { sender }, receiver)
}

/// Validates and starts one complete logical/KMS output-configuration batch.
///
/// The first implementation deliberately supports mode changes on outputs
/// that are already enabled and have a live Smithay presenter. Enable/disable
/// and connector lifecycle changes remain on the hotplug lifecycle path.

fn validate_output_enabled_state(
    output_id: crate::output::OutputId,
    current: &crate::output::DisplayOutput,
    prepared: &crate::output::DisplayOutput,
) -> io::Result<()> {
    // Do not allow the lower-level public configuration queue to bypass
    // the display-manager guard and publish an enabled-state change without
    // a matching native CRTC disable/enable transaction.
    if current.is_enabled() != prepared.is_enabled() {
        return Err(io::Error::other(format!(
            "native CRTC enable/disable transactions are not yet supported for output {output_id}"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{DisplayOutput, OutputMode};

    #[test]
    fn rejects_enabled_state_changes_without_native_crtc_transaction() {
        let mode = OutputMode::new(1920, 1080, 60_000).unwrap();
        let current = DisplayOutput::new(7, "DP-1", vec![mode], mode, 1).unwrap();
        let mut candidate = current.clone();
        candidate.set_enabled(false);

        assert!(validate_output_enabled_state(7, &current, &current).is_ok());
        assert!(validate_output_enabled_state(7, &current, &candidate).is_err());
    }
}

pub(super) fn stage_output_configurations(
    state: &mut WaylandState,
    configurations: &[(
        crate::output::OutputId,
        crate::output::manager::OutputConfiguration,
    )],
    completion: Sender<Result<(), String>>,
) -> io::Result<()> {
    if state.pending_display_configuration.is_some() {
        return Err(io::Error::other(
            "another display configuration is already awaiting KMS completion",
        ));
    }
    if !state.smithay_outputs.staged_mode_outputs().is_empty() {
        return Err(io::Error::other(
            "a previous KMS mode batch is still staged or awaiting rollback",
        ));
    }
    if configurations.is_empty() {
        return Err(io::Error::other("display configuration batch is empty"));
    }

    let candidate = state
        .compositor
        .prepare_output_configurations(configurations)
        .map_err(io::Error::other)?;

    state
        .display_inventory
        .validate_reconcile(candidate.registry())
        .map_err(io::Error::other)?;

    let mut native_modes = Vec::new();
    for (output_id, _) in configurations {
        let current = state
            .compositor
            .output_manager()
            .registry()
            .get(*output_id)
            .ok_or_else(|| io::Error::other(format!("unknown output {output_id}")))?;
        let prepared = candidate
            .registry()
            .get(*output_id)
            .ok_or_else(|| io::Error::other(format!("candidate lost output {output_id}")))?;

        validate_output_enabled_state(*output_id, current, prepared)?;

        if current.current_mode() != prepared.current_mode() {
            if !current.is_enabled() || !prepared.is_enabled() {
                return Err(io::Error::other(format!(
                    "physical mode changes currently require enabled output {output_id}"
                )));
            }
            native_modes.push((
                *output_id,
                prepared.current_mode().width(),
                prepared.current_mode().height(),
                prepared.current_mode().refresh_millihz(),
            ));
        }
    }

    if native_modes.is_empty() {
        let changed = configurations
            .iter()
            .map(|(output_id, _)| *output_id)
            .collect::<Vec<_>>();
        let display = state.display.handle();
        state
            .compositor
            .commit_prepared_output_configurations(&display, &changed, candidate)
            .map_err(io::Error::other)?;
        state
            .display_inventory
            .reconcile_manager(state.compositor.output_manager())
            .map_err(io::Error::other)?;
        let _ = completion.send(Ok(()));
        return Ok(());
    }

    if let Err(stage_error) = state.smithay_outputs.stage_modes(&native_modes) {
        // A failed ensure_mode may itself leave a rollback target if the
        // presenter could not restore its previous KMS state. Retry that
        // recovery immediately when no frame is pending; otherwise the DRM
        // notifier will retry after the matching VBlank safe point.
        match state.smithay_outputs.retry_invalidated_mode_batch() {
            Ok(true) => discard_invalidated_if_rolled_back(state),
            Ok(false) => {}
            Err(rollback_error) => {
                return Err(io::Error::other(format!(
                    "{stage_error}; immediate KMS rollback retry failed: {rollback_error}"
                )));
            }
        }
        return Err(io::Error::other(stage_error));
    }
    let participants = state.smithay_outputs.staged_mode_outputs();
    if participants.is_empty() {
        // The native presenter already uses the requested timing. No VBlank
        // is expected, so publish the candidate without creating a wait state.
        let changed = configurations
            .iter()
            .map(|(output_id, _)| *output_id)
            .collect::<Vec<_>>();
        let display = state.display.handle();
        if let Err(error) = state
            .compositor
            .commit_prepared_output_configurations(&display, &changed, candidate)
        {
            let rollback = state.smithay_outputs.abort_staged_mode_batch();
            return Err(io::Error::other(match rollback {
                Ok(()) => error.to_string(),
                Err(rollback_error) => format!("{error}; KMS rollback failed: {rollback_error}"),
            }));
        }
        state
            .display_inventory
            .reconcile_manager(state.compositor.output_manager())
            .map_err(io::Error::other)?;
        let _ = completion.send(Ok(()));
        return Ok(());
    }

    let changed_outputs = configurations
        .iter()
        .map(|(output_id, _)| *output_id)
        .collect::<Vec<_>>();
    let transaction =
        match PendingDisplayConfiguration::new(candidate, changed_outputs, participants) {
            Ok(transaction) => transaction,
            Err(error) => {
                let rollback = state.smithay_outputs.abort_staged_mode_batch();
                return Err(io::Error::other(match rollback {
                    Ok(()) => error.to_owned(),
                    Err(rollback_error) => {
                        format!("{error}; KMS rollback failed: {rollback_error}")
                    }
                }));
            }
        };
    let transaction = transaction.with_completion(completion);
    state.pending_display_configuration = Some(transaction);
    // Rendering is asynchronous and each presenter is advanced independently
    // by its matching DRM VBlank. Never wait synchronously in the Calloop loop.
    state.compositor.request_all_output_frames();
    Ok(())
}

/// Cancels an in-flight display request after a successful session pause.
///
/// The pause path has already disabled every KMS presenter before calling this
/// helper, so the staged native modes are no longer eligible for completion.
pub(super) fn cancel_pending_for_session_pause(state: &mut WaylandState) {
    if let Some(transaction) = state.pending_display_configuration.take() {
        transaction.complete(Err(
            "display configuration was cancelled because the DRM session was paused".to_owned(),
        ));
    }
}

/// Drops an invalidated logical candidate after the KMS registry confirms
/// that every surviving staged mode has been rolled back.
pub(super) fn discard_invalidated_if_rolled_back(state: &mut WaylandState) {
    let invalidated = state
        .pending_display_configuration
        .as_ref()
        .is_some_and(PendingDisplayConfiguration::is_invalidated);
    if invalidated && state.smithay_outputs.staged_mode_outputs().is_empty() {
        if let Some(transaction) = state.pending_display_configuration.take() {
            transaction.complete(Err(
                "display configuration was cancelled because a DRM output disappeared".to_owned(),
            ));
        }
    }
}

/// Commits a prepared logical candidate only after both transaction trackers
/// confirm that every first post-modeset frame completed successfully.
pub(super) fn complete_if_ready(state: &mut WaylandState) {
    let transaction_ready = state
        .pending_display_configuration
        .as_ref()
        .is_some_and(PendingDisplayConfiguration::is_ready);
    if !transaction_ready || !state.smithay_outputs.staged_mode_batch_ready() {
        return;
    }

    let Some(transaction) = state.pending_display_configuration.take() else {
        return;
    };
    let (candidate, changed_outputs, completion) = match transaction.into_candidate() {
        Ok(candidate) => candidate,
        Err(transaction) => {
            state.pending_display_configuration = Some(transaction);
            return;
        }
    };

    if let Err(error) = state
        .display_inventory
        .validate_reconcile(candidate.registry())
    {
        let rollback = state.smithay_outputs.abort_staged_mode_batch();
        let message = match rollback {
            Ok(()) => {
                format!("AureaOS: display inventory validation failed before commit: {error}")
            }
            Err(rollback_error) => format!(
                "AureaOS: display inventory validation failed before commit: {error}; KMS rollback failed: {rollback_error}"
            ),
        };
        let _ = completion.send(Err(message.clone()));
        state.error = Some(io::Error::other(message));
        return;
    }

    let display = state.display.handle();
    if let Err(error) = state.compositor.commit_prepared_output_configurations(
        &display,
        &changed_outputs,
        candidate,
    ) {
        let rollback = state.smithay_outputs.abort_staged_mode_batch();
        let message = match rollback {
            Ok(()) => {
                format!("AureaOS: Wayland publication failed for display transaction: {error}")
            }
            Err(rollback_error) => format!(
                "AureaOS: Wayland publication failed for display transaction: {error}; KMS rollback failed: {rollback_error}"
            ),
        };
        let _ = completion.send(Err(message.clone()));
        state.error = Some(io::Error::other(message));
        return;
    }

    if let Err(error) = state.smithay_outputs.finalize_staged_mode_batch() {
        // Publication has succeeded, so this is a critical ownership failure:
        // retain the new logical state and report that KMS rollback metadata
        // could not be retired rather than attempting an unsafe partial revert.
        let message = format!(
            "AureaOS: display configuration was published but KMS finalization failed: {error}"
        );
        let _ = completion.send(Err(message.clone()));
        state.error = Some(io::Error::other(message));
        return;
    }

    if let Err(error) = state
        .display_inventory
        .reconcile_manager(state.compositor.output_manager())
    {
        let message = format!(
            "AureaOS: display configuration committed but public inventory refresh failed: {error}"
        );
        let _ = completion.send(Err(message.clone()));
        state.error = Some(io::Error::other(message));
        return;
    }
    let _ = completion.send(Ok(()));
}

/// Drains queued requests without blocking the Calloop thread.
pub(super) fn process_requests(state: &mut WaylandState) {
    loop {
        let request = match state.display_configuration_receiver.try_recv() {
            Ok(request) => request,
            Err(mpsc::TryRecvError::Empty | mpsc::TryRecvError::Disconnected) => break,
        };
        let DisplayConfigurationRequest {
            configurations,
            completion,
        } = request;
        if let Err(error) = stage_output_configurations(state, &configurations, completion.clone())
        {
            let _ = completion.send(Err(error.to_string()));
        }
    }
}
