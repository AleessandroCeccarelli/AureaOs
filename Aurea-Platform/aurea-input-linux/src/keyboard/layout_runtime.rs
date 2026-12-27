// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Event-driven coordinator for software keyboard-layout changes.

use std::{
    collections::VecDeque,
    sync::{
        Arc,
        mpsc::{Receiver, TryRecvError},
    },
};

use aurea_desktop_api::input::keyboard::{
    KeyboardLayoutChange, KeyboardLayoutError, KeyboardLayoutManager,
};

use crate::{LinuxKeyboardEventProcessor, LinuxKeyboardEventProcessorError, compile_xkb_keymap};

/// Failures at the boundary between the layout service and Linux XKB runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxKeyboardLayoutRuntimeError {
    ServiceDisconnected,
    AcknowledgementFailed,
    Processor(LinuxKeyboardEventProcessorError),
    ProcessorSuspended,
    ResumeKeymapUnavailable,
}

/// Coordinates queued layout requests with the seat's ordered keyboard processor.
///
/// The runtime is polled by the same serial event-loop owner that consumes input
/// envelopes. It never waits, sleeps, or creates a second input thread.
pub struct LinuxKeyboardLayoutRuntime {
    manager: Arc<dyn KeyboardLayoutManager>,
    changes: Receiver<KeyboardLayoutChange>,
    pending: VecDeque<KeyboardLayoutChange>,
    disconnected: bool,
}

impl LinuxKeyboardLayoutRuntime {
    /// Subscribes before the caller starts accepting layout selections.
    pub fn new(manager: Arc<dyn KeyboardLayoutManager>) -> Self {
        let changes = manager.subscribe();
        Self {
            manager,
            changes,
            pending: VecDeque::new(),
            disconnected: false,
        }
    }

    /// Collects requests and applies them in request order when the seat is quiescent.
    ///
    /// Call after each ordered input envelope and whenever the event loop wakes
    /// for other work. A request at the head blocks later requests until it has
    /// been applied and acknowledged. The active keymap remains unchanged while
    /// any logical key is held.
    pub fn poll(
        &mut self,
        processor: &mut LinuxKeyboardEventProcessor,
        seat: &aurea_input::KeyboardSeatManager,
    ) -> Result<usize, LinuxKeyboardLayoutRuntimeError> {
        if processor.is_suspended() {
            return Err(LinuxKeyboardLayoutRuntimeError::ProcessorSuspended);
        }

        loop {
            match self.changes.try_recv() {
                Ok(change) => self.pending.push_back(change),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.disconnected = true;
                    break;
                }
            }
        }

        let mut completed = 0;
        loop {
            let Some(change) = self.pending.front().cloned() else {
                break;
            };

            if !processor.pressed_keys(seat).is_empty() {
                break;
            }

            let result = compile_xkb_keymap(&change.selection.active)
                .and_then(|keymap| keymap.into_state())
                .map_err(|_| KeyboardLayoutError::BackendFailure)
                .and_then(|replacement| {
                    processor
                        .replace_keymap(replacement, &change.selection.active, seat)
                        .map_err(|_| KeyboardLayoutError::BackendFailure)
                });

            self.manager
                .complete_layout_change(change.request_id, result)
                .map_err(|_| LinuxKeyboardLayoutRuntimeError::AcknowledgementFailed)?;

            self.pending.pop_front();
            completed += 1;
        }

        if self.disconnected {
            return Err(LinuxKeyboardLayoutRuntimeError::ServiceDisconnected);
        }

        Ok(completed)
    }

    /// Quiesces the processor before the platform suspends the input backend.
    pub fn suspend(
        &mut self,
        processor: &mut LinuxKeyboardEventProcessor,
        seat: &mut aurea_input::KeyboardSeatManager,
    ) -> Result<usize, LinuxKeyboardLayoutRuntimeError> {
        processor
            .suspend(seat)
            .map_err(LinuxKeyboardLayoutRuntimeError::Processor)
    }

    /// Rebuilds the currently confirmed keymap and resumes keyboard processing.
    ///
    /// Queued user layout requests remain queued and are applied by the next
    /// poll after resume, preserving their original FIFO order.
    pub fn resume(
        &mut self,
        processor: &mut LinuxKeyboardEventProcessor,
        seat: &aurea_input::KeyboardSeatManager,
    ) -> Result<(), LinuxKeyboardLayoutRuntimeError> {
        let active = processor.active_layout().clone();
        let replacement = compile_xkb_keymap(&active)
            .and_then(|keymap| keymap.into_state())
            .map_err(|_| LinuxKeyboardLayoutRuntimeError::ResumeKeymapUnavailable)?;
        processor
            .resume(replacement, seat)
            .map_err(LinuxKeyboardLayoutRuntimeError::Processor)
    }

    /// Number of requests received but not yet acknowledged.
    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }
}
