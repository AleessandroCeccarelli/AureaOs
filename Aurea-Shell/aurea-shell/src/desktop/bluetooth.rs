// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Technology-independent Bluetooth inventory consumed by System Settings.

/// Bluetooth adapter state exposed to native desktop surfaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothAdapterState {
    pub id: String,
    pub name: Option<String>,
    pub powered: bool,
    pub discoverable: bool,
    pub discovering: bool,
}

/// Bluetooth peer state exposed to native desktop surfaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothDeviceState {
    pub id: String,
    pub name: Option<String>,
    pub paired: bool,
    pub connected: bool,
    pub trusted: bool,
}

/// Safe, presentation-independent details for a pending pairing confirmation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BluetoothPairingPromptKind {
    RequestPinCode,
    RequestPasskey,
    ConfirmPasskey { passkey: u32 },
    AuthorizePairing,
    AuthorizeService { uuid: String },
    DisplayPasskey { passkey: u32, entered: u16 },
    DisplayPinCode { pin_code: String },
}

/// A pending Agent1 request surfaced to the unified System Settings page.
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
    pub fn available(&self) -> bool { self.available }
    pub fn adapters(&self) -> &[BluetoothAdapterState] { &self.adapters }
    pub fn devices(&self) -> &[BluetoothDeviceState] { &self.devices }
    pub fn powered_adapter_count(&self) -> usize {
        self.adapters.iter().filter(|adapter| adapter.powered).count()
    }
    pub fn pending_pairing_prompts(&self) -> &[BluetoothPairingPromptState] { &self.pending_pairing_prompts }
    pub fn upsert_pairing_prompt(&mut self, prompt: BluetoothPairingPromptState) {
        if let Some(existing) = self.pending_pairing_prompts.iter_mut().find(|item| item.request_id == prompt.request_id) {
            *existing = prompt;
            return;
        }
        if self.pending_pairing_prompts.len() >= 16 { self.pending_pairing_prompts.remove(0); }
        self.pending_pairing_prompts.push(prompt);
    }
    pub fn remove_pairing_prompt(&mut self, request_id: u64) {
        self.pending_pairing_prompts.retain(|prompt| prompt.request_id != request_id);
    }
    pub fn connected_device_count(&self) -> usize {
        self.devices.iter().filter(|device| device.connected).count()
    }
    pub fn replace(&mut self, adapters: Vec<BluetoothAdapterState>, devices: Vec<BluetoothDeviceState>) {
        self.adapters = adapters;
        self.devices = devices;
        self.available = true;
    }
    pub fn mark_unavailable(&mut self) {
        self.adapters.clear();
        self.devices.clear();
        self.pending_pairing_prompts.clear();
        self.available = false;
    }
}
