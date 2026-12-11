// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! power responsibilities for the Shell runtime.

use super::*;

    fn publish_power_confirmation(&self) {
        let presentation =
            self.pending_power_request
                .as_ref()
                .map(|request| PowerConfirmationPresentation {
                    action: request.action,
                    state: request.state,
                });
        self.power_confirmation.set(presentation);
    }

    /// Attaches the in-process Power1 inbox and retains its private Shell capability.
    pub fn attach_power_service(
        &mut self,
        receiver: Receiver<PowerRequestSnapshot>,
        handle: ShellConfirmationHandle<LogindBackend>,
    ) {
        self.power_request_receiver = Some(receiver);
        self.power_confirmation_handle = Some(handle);
    }

    /// Returns the request currently awaiting a visible Shell confirmation surface.
    pub fn pending_power_request(&self) -> Option<&PowerRequestSnapshot> {
        self.pending_power_request.as_ref()
    }

    /// Reports whether a confirmed transition is still being processed.
    pub fn power_confirmation_in_progress(&self) -> bool {
        self.power_confirmation_in_progress
    }

    /// Explicitly approves the pending request on a worker thread.
    /// This method is invoked only by the compositor's explicit confirmation control.
    pub fn confirm_pending_power_request(&mut self) -> Result<(), String> {
        if self.power_confirmation_in_progress {
            return Err("A power transition is already being processed".into());
        }
        let request_id = self
            .pending_power_request
            .as_ref()
            .filter(|request| {
                request.state == aurea_desktop_api::power::PowerRequestState::AwaitingConfirmation
            })
            .map(|request| request.id.clone())
            .ok_or_else(|| "There is no pending power request to confirm".to_string())?;
        let handle = self
            .power_confirmation_handle
            .as_ref()
            .cloned()
            .ok_or_else(|| "The trusted Shell power capability is unavailable".to_string())?;
        let (sender, receiver) = mpsc::channel();
        std::thread::Builder::new()
            .name("aurea-power-confirm".into())
            .spawn(move || {
                let _ = sender.send(handle.confirm_request(&request_id));
            })
            .map_err(|error| format!("Unable to start power worker: {error}"))?;
        self.power_result_receiver = Some(receiver);
        self.power_confirmation_in_progress = true;
        Ok(())
    }

    /// Cancels the pending request without invoking the platform backend.
    pub fn cancel_pending_power_request(&mut self) -> Result<(), String> {
        if self.power_confirmation_in_progress {
            return Err("A confirmed power transition cannot be cancelled here".into());
        }
        let request_id = self
            .pending_power_request
            .as_ref()
            .map(|request| request.id.clone())
            .ok_or_else(|| "There is no pending power request to cancel".to_string())?;
        let handle = self
            .power_confirmation_handle
            .as_ref()
            .ok_or_else(|| "The trusted Shell power capability is unavailable".to_string())?;
        let result = handle
            .cancel_request(&request_id)
            .map_err(|error| error.to_string())?;
        self.pending_power_request = Some(result);
        self.desktop.panels.close();
        Ok(())
    }

    /// Retrieves the last completed platform result for presentation by Shell UI.
    pub fn take_power_result(&mut self) -> Option<Result<PowerRequestSnapshot, PowerManagerError>> {
        self.last_power_result.take()
    }

    pub(super) fn receive_power_result(&mut self) {
        let Some(receiver) = &self.power_result_receiver else {
            return;
        };
        match receiver.try_recv() {
            Ok(result) => {
                self.power_confirmation_in_progress = false;
                match &result {
                    Ok(snapshot) => {
                        self.pending_power_request = Some(snapshot.clone());
                        // A rejected operation must remain visible. Closing the
                        // panel here made logind/Polkit failures look like a
                        // successful click with no explanation.
                        if matches!(
                            snapshot.state,
                            aurea_desktop_api::power::PowerRequestState::Accepted
                                | aurea_desktop_api::power::PowerRequestState::Cancelled
                        ) {
                            self.desktop.panels.close();
                        } else {
                            self.desktop.panels.show(DesktopPanel::PowerConfirmation);
                        }
                    }
                    Err(error) => {
                        if let Some(request) = self.pending_power_request.as_mut() {
                            request.state = aurea_desktop_api::power::PowerRequestState::Failed;
                            request.detail = format!("Power operation failed: {error}");
                        }
                        self.desktop.panels.show(DesktopPanel::PowerConfirmation);
                    }
                }
                self.last_power_result = Some(result);
                self.power_result_receiver = None;
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.power_confirmation_in_progress = false;
                if let Some(request) = self.pending_power_request.as_mut() {
                    request.state = aurea_desktop_api::power::PowerRequestState::Failed;
                    request.detail = "Power worker stopped before returning a result".into();
                }
                self.desktop.panels.show(DesktopPanel::PowerConfirmation);
                self.power_result_receiver = None;
            }
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }

    pub(super) fn receive_power_requests(&mut self) {
        if let Some(receiver) = &self.power_request_receiver {
            while let Ok(request) = receiver.try_recv() {
                self.pending_power_request = Some(request);
                self.desktop.panels.show(DesktopPanel::PowerConfirmation);
            }
        }
    }

    /// Collects asynchronous compositor replies and updates recents only after delivery.
