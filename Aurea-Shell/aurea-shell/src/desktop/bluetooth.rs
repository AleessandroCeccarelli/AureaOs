// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Technology-independent Bluetooth inventory consumed by System Settings.

/// Bluetooth adapter state exposed to native desktop surfaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothAdapterState {
    /// Session-local BlueZ object path; never a hardware address.
    pub id: String,
    pub name: Option<String>,
    pub powered: bool,
    pub discoverable: bool,
    pub discovering: bool,
}

/// Bluetooth peer state exposed to native desktop surfaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothDeviceState {
    /// Session-local BlueZ object path; never a hardware address.
    pub id: String,
    pub name: Option<String>,
    pub paired: bool,
    pub connected: bool,
    pub trusted: bool,
    /// Last battery percentage reported by the provider, if the peer exposes it.
    pub battery_percentage: Option<u8>,
    pub service_uuids: Vec<String>,
}

/// Safe, presentation-independent details for a pending pairing confirmation.
#[derive(Clone, PartialEq, Eq)]
pub enum BluetoothPairingPromptKind {
    RequestPinCode,
    RequestPasskey,
    ConfirmPasskey { passkey: u32 },
    AuthorizePairing,
    AuthorizeService { uuid: String },
    DisplayPasskey { passkey: u32, entered: u16 },
    DisplayPinCode { pin_code: String },
}

impl std::fmt::Debug for BluetoothPairingPromptKind {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::RequestPinCode => formatter.write_str("RequestPinCode"),
            Self::RequestPasskey => formatter.write_str("RequestPasskey"),
            Self::ConfirmPasskey { .. } => formatter.write_str("ConfirmPasskey([REDACTED])"),
            Self::AuthorizePairing => formatter.write_str("AuthorizePairing"),
            Self::AuthorizeService { uuid } => formatter
                .debug_struct("AuthorizeService")
                .field("uuid", uuid)
                .finish(),
            Self::DisplayPasskey { .. } => formatter.write_str("DisplayPasskey([REDACTED])"),
            Self::DisplayPinCode { .. } => formatter.write_str("DisplayPinCode([REDACTED])"),
        }
    }
}

impl Drop for BluetoothPairingPromptKind {
    fn drop(&mut self) {
        if let Self::DisplayPinCode { pin_code } = self {
            zeroize::Zeroize::zeroize(pin_code);
        }
    }
}

/// A pending Agent1 request surfaced to the unified System Settings page.
///
/// PIN/passkey input is deliberately not stored here; it is submitted directly
/// to the pairing broker and never becomes part of a desktop snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothPairingPromptState {
    pub request_id: u64,
    pub device_id: String,
    pub kind: BluetoothPairingPromptKind,
}

/// Complete last-known Bluetooth inventory for the current Shell session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BluetoothInventoryState {
    adapters: Vec<BluetoothAdapterState>,
    devices: Vec<BluetoothDeviceState>,
    available: bool,
    pending_pairing_prompts: Vec<BluetoothPairingPromptState>,
}

impl BluetoothInventoryState {
    /// Maximum number of outstanding pairing requests retained for presentation.
    pub const MAX_PENDING_PAIRING_PROMPTS: usize = 16;

    pub fn available(&self) -> bool {
        self.available
    }

    pub fn adapters(&self) -> &[BluetoothAdapterState] {
        &self.adapters
    }

    pub fn devices(&self) -> &[BluetoothDeviceState] {
        &self.devices
    }

    pub fn powered_adapter_count(&self) -> usize {
        self.adapters
            .iter()
            .filter(|adapter| adapter.powered)
            .count()
    }

    pub fn pending_pairing_prompts(&self) -> &[BluetoothPairingPromptState] {
        &self.pending_pairing_prompts
    }

    /// Inserts or refreshes a prompt without allowing an unbounded UI queue.
    pub fn upsert_pairing_prompt(&mut self, prompt: BluetoothPairingPromptState) {
        if let Some(existing) = self
            .pending_pairing_prompts
            .iter_mut()
            .find(|item| item.request_id == prompt.request_id)
        {
            *existing = prompt;
            return;
        }

        if self.pending_pairing_prompts.len() >= Self::MAX_PENDING_PAIRING_PROMPTS {
            self.pending_pairing_prompts.remove(0);
        }
        self.pending_pairing_prompts.push(prompt);
    }

    pub fn remove_pairing_prompt(&mut self, request_id: u64) {
        self.pending_pairing_prompts
            .retain(|prompt| prompt.request_id != request_id);
    }

    pub fn connected_device_count(&self) -> usize {
        self.devices
            .iter()
            .filter(|device| device.connected)
            .count()
    }

    /// Replaces the complete inventory and drops prompts for peers that vanished.
    ///
    /// BlueZ can remove a device while an Agent1 prompt is still visible. Keeping
    /// that prompt would expose an action against a stale object path, so every
    /// complete inventory refresh reconciles pending prompts with known peers.
    pub fn replace(
        &mut self,
        adapters: Vec<BluetoothAdapterState>,
        devices: Vec<BluetoothDeviceState>,
    ) {
        self.adapters = adapters;
        self.devices = devices;
        self.pending_pairing_prompts.retain(|prompt| {
            self.devices
                .iter()
                .any(|device| device.id == prompt.device_id)
        });
        self.available = true;
    }

    /// Clears all Bluetooth state when BlueZ disappears from the system bus.
    pub fn mark_unavailable(&mut self) {
        self.adapters.clear();
        self.devices.clear();
        self.pending_pairing_prompts.clear();
        self.available = false;
    }
}

#[cfg(test)]
#[path = "../../tests/unit/desktop/bluetooth_tests.rs"]
mod tests;
