// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Fixed Dock System Area status-symbol artwork.

use super::*;
use aurea_human_interfaces::{SymbolName, SymbolVariant};

impl SmithayDrmOutput {
    pub(super) fn prepare_dock_system_area(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        elements: &mut Vec<AureaGlesRenderElement>,
        dock: aurea_desktop_api::desktop::DockPresentation,
        scale: f64,
        offset_y: f64,
        motion_alpha: f32,
    ) -> Result<(), String> {
                // The fixed System Area is anchored to the right reservation, never
                // positioned from the running-app collection. Its glyphs are selected
                // exclusively from the Shell-published immutable service snapshot.
                let system_status = scene.dock_system_status();
                let audio_symbol = if system_status.audio.muted {
                    SymbolName::AudioVolumeMute
                } else {
                    SymbolName::AudioVolume
                };
                let network_symbol = match system_status.network {
                    aurea_desktop_api::desktop::DockNetworkState::Wireless { .. } => {
                        SymbolName::NetworkWireless
                    }
                    _ => SymbolName::NetworkCheck,
                };
                let bluetooth_symbol = match system_status.bluetooth.activity {
                    aurea_desktop_api::desktop::DockBluetoothActivity::Discovering
                    | aurea_desktop_api::desktop::DockBluetoothActivity::Pairing => {
                        SymbolName::BluetoothSearching
                    }
                    aurea_desktop_api::desktop::DockBluetoothActivity::Idle => SymbolName::Bluetooth,
                };
                let system_icons = [
                    (
                        aurea_desktop_api::desktop::DockSystemControl::Volume,
                        audio_symbol,
                        1.0_f32,
                    ),
                    (
                        aurea_desktop_api::desktop::DockSystemControl::Network,
                        network_symbol,
                        if matches!(
                            system_status.network,
                            aurea_desktop_api::desktop::DockNetworkState::Unavailable
                                | aurea_desktop_api::desktop::DockNetworkState::Disconnected
                                | aurea_desktop_api::desktop::DockNetworkState::WirelessDisabled
                                | aurea_desktop_api::desktop::DockNetworkState::WirelessDisconnected
                                | aurea_desktop_api::desktop::DockNetworkState::EthernetDisconnected
                        ) {
                            0.58
                        } else {
                            1.0
                        },
                    ),
                    (
                        aurea_desktop_api::desktop::DockSystemControl::Bluetooth,
                        bluetooth_symbol,
                        if system_status.bluetooth.available && system_status.bluetooth.enabled {
                            1.0
                        } else {
                            0.58
                        },
                    ),
                    (
                        aurea_desktop_api::desktop::DockSystemControl::Clock,
                        SymbolName::Clock,
                        1.0,
                    ),
                ];
                for (control, symbol, status_alpha) in system_icons {
                    let descriptor = fluent_symbol_asset(
                        symbol,
                        SymbolVariant::Regular,
                        scene.context_menu_theme(),
                        scale,
                    );
                    let Some(snapshot) = self
                        .desktop_artwork_snapshots
                        .get(&descriptor.key)
                        .and_then(Option::as_ref)
                        .cloned()
                    else {
                        continue;
                    };
                    self.desktop_artwork_cache
                        .prepare(renderer, descriptor.key, snapshot)
                        .map_err(|error| format!("Dock System Area symbol upload failed: {error}"))?;
                    let icon_rect = dock.system_control_icon_rect(control);
                    let icon_size = (f64::from(icon_rect.width) * scale).round() as i32;
                    let icon_x = f64::from(icon_rect.x) * scale;
                    let icon_y = (f64::from(icon_rect.y) + offset_y) * scale;
                    if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
                        &descriptor.key,
                        (icon_x, icon_y),
                        (icon_size, icon_size),
                        scale,
                        motion_alpha * status_alpha,
                        smithay::backend::renderer::element::Kind::Unspecified,
                    ) {
                        elements.insert(0, element.into());
                    }
                }
        Ok(())
    }
}
