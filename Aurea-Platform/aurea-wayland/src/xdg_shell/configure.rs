// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-xdg_surface configure serial ordering and acknowledgement state.

use std::collections::VecDeque;

/// One immutable configure snapshot awaiting client acknowledgement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ConfigureRecord<State> {
    pub(super) serial: u32,
    pub(super) state: State,
}

/// Configure queue protocol errors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ConfigureQueueError {
    DuplicateOutstandingSerial,
    UnknownOrStaleSerial,
}

/// Tracks outstanding configure events for exactly one xdg_surface.
///
/// Acknowledging a serial consumes it and every earlier outstanding serial.
/// Multiple increasing acknowledgements before the next surface commit are
/// allowed; only the last acknowledged snapshot is returned for that commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ConfigureQueue<State> {
    outstanding: VecDeque<ConfigureRecord<State>>,
    acknowledged_for_commit: Option<ConfigureRecord<State>>,
}

impl<State> Default for ConfigureQueue<State> {
    fn default() -> Self {
        Self {
            outstanding: VecDeque::new(),
            acknowledged_for_commit: None,
        }
    }
}

impl<State> ConfigureQueue<State> {
    pub(super) fn push(
        &mut self,
        serial: u32,
        state: State,
    ) -> Result<(), ConfigureQueueError> {
        if self.outstanding.iter().any(|entry| entry.serial == serial) {
            return Err(ConfigureQueueError::DuplicateOutstandingSerial);
        }
        self.outstanding.push_back(ConfigureRecord { serial, state });
        Ok(())
    }

    pub(super) fn acknowledge(
        &mut self,
        serial: u32,
    ) -> Result<(), ConfigureQueueError> {
        let Some(index) = self.outstanding.iter().position(|entry| entry.serial == serial) else {
            return Err(ConfigureQueueError::UnknownOrStaleSerial);
        };

        let mut acknowledged = None;
        for _ in 0..=index {
            acknowledged = self.outstanding.pop_front();
        }
        self.acknowledged_for_commit = acknowledged;
        Ok(())
    }

    /// Returns the last acknowledged configure snapshot for the next commit.
    pub(super) fn take_acknowledged_for_commit(&mut self) -> Option<ConfigureRecord<State>> {
        self.acknowledged_for_commit.take()
    }

    pub(super) fn outstanding_len(&self) -> usize {
        self.outstanding.len()
    }
}


/// Immutable state sent as one xdg_toplevel configure sequence.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct ToplevelConfigureState {
    pub(super) width: i32,
    pub(super) height: i32,
    pub(super) states: Vec<u8>,
}

/// Per-xdg_surface coordinator for configure emission and acknowledgement.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct XdgConfigureManager {
    queue: ConfigureQueue<ToplevelConfigureState>,
}

impl XdgConfigureManager {
    /// Records a configure before its terminal xdg_surface.configure event is sent.
    pub(super) fn record(
        &mut self,
        serial: u32,
        state: ToplevelConfigureState,
    ) -> Result<(), ConfigureQueueError> {
        self.queue.push(serial, state)
    }

    /// Acknowledges one sent configure and all earlier outstanding serials.
    pub(super) fn acknowledge(
        &mut self,
        serial: u32,
    ) -> Result<ConfigureRecord<ToplevelConfigureState>, ConfigureQueueError> {
        self.queue.acknowledge(serial)?;
        self.queue
            .take_acknowledged_for_commit()
            .ok_or(ConfigureQueueError::UnknownOrStaleSerial)
    }

    /// Returns the latest acknowledged snapshot at the next surface commit.
    pub(super) fn take_for_commit(
        &mut self,
    ) -> Option<ConfigureRecord<ToplevelConfigureState>> {
        self.queue.take_acknowledged_for_commit()
    }
}
