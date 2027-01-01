// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! Coalesces provider changes and publishes Desktop1 invalidation signals.

use std::{
    sync::{Arc, mpsc::{self, Receiver, RecvTimeoutError, Sender}},
    thread::{self, JoinHandle},
    time::Duration,
};

use aurea_desktop_api::{
    appearance::{AppearanceController, AppearanceProvider, typography::TypographyProvider, wire::{
        color_scheme_wire_id, font_family_preference_kind_wire_id, form_profile_wire_id,
        palette_wire_id, theme_preference_wire_id,
    }},
    fonts::{FontCatalogChange, FontCatalogProvider},
};
use zbus::blocking::Connection;

const OBJECT_PATH: &str = "/org/aureaos/Desktop1";
const SIGNAL_POLL_INTERVAL: Duration = Duration::from_millis(200);

pub(crate) struct DesktopSignalWorker {
    stop: Sender<()>,
    worker: Option<JoinHandle<()>>,
}

impl DesktopSignalWorker {
    pub(crate) fn start(
        font_changes: Receiver<FontCatalogChange>,
        appearance_changes: Receiver<aurea_desktop_api::appearance::AppearanceSnapshot>,
        typography_changes: Receiver<aurea_desktop_api::appearance::typography::TypographySnapshot>,
        appearance: AppearanceController,
        typography_provider: Arc<dyn TypographyProvider>,
        connection: Connection,
    ) -> Result<Self, String> {
        let (stop, stopped) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("aurea-desktop-signals".to_owned())
            .spawn(move || run(
                font_changes, appearance_changes, typography_changes,
                appearance, typography_provider, stopped, connection,
            ))
            .map_err(|error| format!("desktop signal worker failed: {error}"))?;
        Ok(Self { stop, worker: Some(worker) })
    }

    pub(crate) fn stop(&mut self) {
        let _ = self.stop.send(());
        if let Some(worker) = self.worker.take() && worker.join().is_err() {
            eprintln!("AureaOS: desktop signal worker terminated unexpectedly");
        }
    }
}

impl Drop for DesktopSignalWorker {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run(
    font_changes: Receiver<FontCatalogChange>,
    appearance_changes: Receiver<aurea_desktop_api::appearance::AppearanceSnapshot>,
    typography_changes: Receiver<aurea_desktop_api::appearance::typography::TypographySnapshot>,
    appearance: AppearanceController,
    typography_provider: Arc<dyn TypographyProvider>,
    stopped: Receiver<()>,
    connection: Connection,
) {
    loop {
        match stopped.try_recv() {
            Ok(()) | Err(mpsc::TryRecvError::Disconnected) => break,
            Err(mpsc::TryRecvError::Empty) => {}
        }

        for change in font_changes.try_iter() {
            if let Err(error) = connection.emit_signal(
                None::<&str>, OBJECT_PATH, "org.aureaos.Desktop1.FontCatalog1",
                "CatalogChanged", &(change.generation.0, "catalog-replaced"),
            ) {
                eprintln!("AureaOS: font catalog invalidation signal failed: {error}");
            }
        }

        let appearance_changed = appearance_changes.try_iter().last().is_some();
        let typography_changed = typography_changes.try_iter().last().is_some();
        if appearance_changed || typography_changed {
            let visual = appearance.snapshot();
            let typography = typography_provider.snapshot();
            let payload = (
                theme_preference_wire_id(visual.preference),
                color_scheme_wire_id(visual.color_scheme),
                palette_wire_id(visual.palette),
                form_profile_wire_id(visual.form),
                visual.reduced_motion,
                visual.reduced_transparency,
                visual.high_contrast,
                font_family_preference_kind_wire_id(&typography.preference),
                typography.family_name,
                typography.generation,
            );
            if let Err(error) = connection.emit_signal(
                None::<&str>, OBJECT_PATH, "org.aureaos.Desktop1.Appearance1",
                "AppearanceChanged", &payload,
            ) {
                eprintln!("AureaOS: appearance change signal failed: {error}");
            }
        }

        match stopped.recv_timeout(SIGNAL_POLL_INTERVAL) {
            Ok(()) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}
