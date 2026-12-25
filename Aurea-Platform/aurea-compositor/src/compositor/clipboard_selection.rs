// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Synchronization of application-owned Clipboard offers with Wayland selection.

use super::AureaCompositor;

impl AureaCompositor {
    /// Publishes provider-owned application selections into Smithay's native
    /// data-device. Native Wayland selections remain owned by Smithay and are
    /// never mirrored back into the provider.
    pub(crate) fn poll_clipboard_selection_events(&mut self) {
        let Some(receiver) = self.clipboard_selection_events.take() else {
            return;
        };
        let mut changed = false;
        let mut disconnected = false;
        loop {
            match receiver.try_recv() {
                Ok(_) => changed = true,
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }
        if !disconnected {
            self.clipboard_selection_events = Some(receiver);
        }
        if !changed {
            return;
        }
        let Some(provider) = self.clipboard_provider.as_ref() else {
            return;
        };
        let snapshot = provider.snapshot();
        // Native Wayland selections are never mirrored into ClipboardService.
        // Therefore both provider-owned offers (owner == None) and offers
        // published through the authenticated ApplicationClipboard facade
        // (owner == Some) must be exposed as compositor-owned data-device
        // selections. The owner ID remains provider-internal; Wayland reads
        // are authorized against the exact receiving client in send_selection.
        let Some(offer) = snapshot.offer else {
            // A provider clear may follow a failed observation of a newer
            // native Wayland selection. Never clear that native selection:
            // only Smithay selections carrying compositor user data belong
            // to ClipboardService and may be withdrawn here.
            if smithay::wayland::selection::data_device::current_data_device_selection_userdata::<
                Self,
            >(&self.seat)
            .is_some()
            {
                smithay::wayland::selection::data_device::clear_data_device_selection(
                    &self.display_handle,
                    &self.seat,
                );
            }
            return;
        };
        let mime_types = offer
            .mime_types()
            .iter()
            .map(|mime_type| mime_type.as_str().to_owned())
            .collect();
        smithay::wayland::selection::data_device::set_data_device_selection::<Self>(
            &self.display_handle,
            &self.seat,
            mime_types,
            offer.id(),
        );
    }

}
