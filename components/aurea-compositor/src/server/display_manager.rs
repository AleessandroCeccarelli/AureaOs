// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Thread-safe public display-manager bridge to the Calloop-owned KMS pipeline.

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, RwLock, mpsc::{Receiver, Sender}},
};

use aurea_desktop_api::display::{
    select_display_mode, DisplayConfiguration, DisplayEvent, DisplayId, DisplayManager,
    DisplayManagerError, DisplayManagerSnapshot, DisplayPolicyContext, DisplayScale,
};
use crate::{
    output::{OutputId, OutputMode, manager::{OutputConfiguration, OutputScale}},
    output::scale::ScaleFactor,
};

use super::display_configuration::DisplayConfigurationHandle;

/// Public, cloneable display service handle.
///
/// Configuration is translated into compositor-native output requests and
/// completed asynchronously by the Calloop owner. The caller may wait for the
/// result; the Wayland event loop itself never waits for a VBlank.
#[derive(Clone)]
pub struct CompositorDisplayManager {
    configuration: DisplayConfigurationHandle,
    snapshot: Arc<RwLock<DisplayManagerSnapshot>>,
    output_ids: Arc<RwLock<BTreeMap<DisplayId, OutputId>>>,
    subscribers: Arc<Mutex<Vec<Sender<DisplayEvent>>>>,
}

impl CompositorDisplayManager {
    pub(super) fn new(
        configuration: DisplayConfigurationHandle,
        snapshot: Arc<RwLock<DisplayManagerSnapshot>>,
        output_ids: Arc<RwLock<BTreeMap<DisplayId, OutputId>>>,
        subscribers: Arc<Mutex<Vec<Sender<DisplayEvent>>>>,
    ) -> Self {
        Self { configuration, snapshot, output_ids, subscribers }
    }

    fn translate(
        &self,
        request: DisplayConfiguration,
    ) -> Result<Vec<(OutputId, OutputConfiguration)>, DisplayManagerError> {
        request.validate()?;
        let snapshot = self.snapshot.read().map_err(|_| DisplayManagerError::ConfigurationRejected)?;
        let output_ids = self.output_ids.read().map_err(|_| DisplayManagerError::ConfigurationRejected)?;

        let mut translated = Vec::with_capacity(request.outputs.len());
        for requested in &request.outputs {
            let output_id = *output_ids.get(&requested.display)
                .ok_or(DisplayManagerError::UnknownDisplay)?;
            let descriptor = snapshot.displays.iter()
                .find(|display| display.id == requested.display && display.connected)
                .ok_or(DisplayManagerError::UnknownDisplay)?;
            let placement = request.layout.placements.iter()
                .find(|placement| placement.display == requested.display)
                .ok_or(DisplayManagerError::UnknownDisplay)?;
            let current_placement = snapshot.configuration.layout.placements.iter()
                .find(|current| current.display == requested.display)
                .ok_or(DisplayManagerError::UnknownDisplay)?;

            // Output enable/disable requires a separate native CRTC lifecycle
            // transaction. Reject it rather than changing only Wayland state.
            if placement.enabled != current_placement.enabled {
                return Err(DisplayManagerError::ConfigurationRejected);
            }

            let selected = select_display_mode(
                descriptor,
                request.management_mode,
                requested.mode,
                requested.refresh_policy,
                DisplayPolicyContext::default(),
            ).map_err(|_| DisplayManagerError::InvalidMode)?;
            let mode = selected.mode();
            let native_mode = OutputMode::new(mode.width(), mode.height(), mode.refresh_millihz())
                .ok_or(DisplayManagerError::InvalidMode)?;
            let scale = ScaleFactor::new(placement.scale.numerator())
                .ok_or(DisplayManagerError::ConfigurationRejected)?;

            translated.push((
                output_id,
                OutputConfiguration {
                    mode: Some(native_mode),
                    scale: Some(OutputScale::Fractional(scale)),
                    position: Some((placement.position.x, placement.position.y)),
                    ..OutputConfiguration::default()
                },
            ));
        }

        Ok(translated)
    }
}

impl DisplayManager for CompositorDisplayManager {
    fn snapshot(&self) -> DisplayManagerSnapshot {
        self.snapshot.read()
            .map(|snapshot| snapshot.clone())
            .unwrap_or_else(|_| DisplayManagerSnapshot {
                displays: Vec::new(),
                configuration: DisplayConfiguration {
                    management_mode: Default::default(),
                    layout: Default::default(),
                    outputs: Vec::new(),
                },
            })
    }

    fn apply_configuration(
        &self,
        configuration: DisplayConfiguration,
    ) -> Result<(), DisplayManagerError> {
        let management_mode = configuration.management_mode;
        let refresh_policies = configuration.outputs.iter()
            .map(|output| (output.display, output.refresh_policy))
            .collect::<BTreeMap<_, _>>();
        let translated = self.translate(configuration)?;
        let completion = self.configuration.submit(translated)
            .map_err(|_| DisplayManagerError::ApplyFailed)?;
        match completion.recv() {
            Ok(Ok(())) => {
                if let Ok(mut snapshot) = self.snapshot.write() {
                    snapshot.configuration.management_mode = management_mode;
                    for output in &mut snapshot.configuration.outputs {
                        if let Some(policy) = refresh_policies.get(&output.display) {
                            output.refresh_policy = *policy;
                        }
                    }
                }
                Ok(())
            },
            Ok(Err(message)) if message.to_ascii_lowercase().contains("rollback failed") => {
                Err(DisplayManagerError::RollbackFailed)
            }
            Ok(Err(_)) | Err(_) => Err(DisplayManagerError::ApplyFailed),
        }
    }

    fn subscribe(&self) -> Receiver<DisplayEvent> {
        let (sender, receiver) = std::sync::mpsc::channel();
        if let Ok(mut subscribers) = self.subscribers.lock() {
            subscribers.push(sender);
        }
        receiver
    }
}
