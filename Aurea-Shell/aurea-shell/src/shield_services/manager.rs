// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield Shell service manager
// Copyright (C) 2027 Alessandro Ceccarelli

//! Owns Shield's trusted service graph and its dedicated worker thread.

use std::{
    io,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    sync::mpsc,
    thread::{self, JoinHandle},
};

use aurea_desktop_api::{
    application::PermissionBroker,
    security::{
        ScanResourceBudget, ShieldProtectionProfile, ShieldProtectionSettings,
        ShieldProtectionStatusController,
    },
};
use aurea_security::{
    ClamdClient, DenyUnverifiedPreExecutionTriggers, ScanCoordinatorConfig,
    ShieldBrokerPolicy, ShieldPersistence, ShieldService,
};
use aurea_storage_local::LocalStorageBackend;

use super::ShieldRuntimeDirectory;

/// Owns the service worker for one Shell session.
pub(super) struct ShieldServicesManager {
    // Keep the validated private runtime directory alive for the full socket
    // service lifetime; the IPC server owns removal of the socket itself.
    _runtime_directory: ShieldRuntimeDirectory,
    shutdown: Arc<AtomicBool>,
    worker: Option<JoinHandle<io::Result<()>>>,
    status: ShieldProtectionStatusController,
}

impl ShieldServicesManager {
    /// Opens durable state, binds the authenticated IPC service and starts it.
    pub(super) fn start(permissions: Arc<dyn PermissionBroker>) -> io::Result<Self> {
        let runtime_directory = ShieldRuntimeDirectory::open()?;
        let socket_path = runtime_directory.socket_path();
        let backend = LocalStorageBackend::new(shield_data_root()?)
            .map_err(|error| io::Error::other(format!("Shield storage unavailable: {error:?}")))?;
        let (settings, journal) = ShieldPersistence::open(&backend)
            .map_err(|error| io::Error::other(format!("Shield persistence unavailable: {error}")))?
            .into_parts();

        // Resource posture is derived from the persisted user profile. The
        // profile changes only Shield-owned bounded work; it never changes
        // baseline OS security controls or caller authorization.
        let profile = settings.settings().profile();
        let (workers, queue, cpu_ms, wall_ms, memory_bytes, io_bytes, file_bytes, depth, concurrency) =
            match profile {
                ShieldProtectionProfile::Essential => (
                    1,
                    4,
                    2_000,
                    15_000,
                    16 * 1024 * 1024,
                    32 * 1024 * 1024,
                    32 * 1024 * 1024,
                    4,
                    1,
                ),
                ShieldProtectionProfile::Balanced => (
                    2,
                    8,
                    5_000,
                    30_000,
                    32 * 1024 * 1024,
                    100 * 1024 * 1024,
                    100 * 1024 * 1024,
                    8,
                    2,
                ),
                ShieldProtectionProfile::Advanced => (
                    4,
                    12,
                    10_000,
                    45_000,
                    64 * 1024 * 1024,
                    200 * 1024 * 1024,
                    200 * 1024 * 1024,
                    12,
                    4,
                ),
            };
        let scan_config = ScanCoordinatorConfig::new(workers, queue)
            .map_err(|error| io::Error::other(format!("invalid Shield scan configuration: {error:?}")))?;
        let budget = ScanResourceBudget::new(
            cpu_ms,
            wall_ms,
            memory_bytes,
            io_bytes,
            file_bytes,
            depth,
            concurrency,
        )
        .map_err(|error| io::Error::other(format!("invalid Shield resource budget: {error:?}")))?;
        let service = ShieldService::bind_image_catalog(
            socket_path,
            scan_config,
            ShieldBrokerPolicy::new(budget),
            Arc::new(ClamdClient::new()),
            permissions,
            Arc::new(DenyUnverifiedPreExecutionTriggers),
            journal,
        )?;

        let shutdown = Arc::new(AtomicBool::new(false));
        let worker_shutdown = Arc::clone(&shutdown);
        let status = ShieldProtectionStatusController::new();
        let worker_status = status.clone();
        let (ready_sender, ready_receiver) = mpsc::sync_channel(1);
        let worker = thread::Builder::new()
            .name("aurea-shield-service".to_owned())
            .spawn(move || {
                service.run_until_with_status_and_ready(
                    settings.settings(),
                    worker_shutdown,
                    worker_status,
                    |result| {
                        // The manager is waiting for this one-shot activation
                        // result. A disconnected receiver means startup owner
                        // has already gone away; serving still observes shutdown.
                        let _ = ready_sender.send(result);
                    },
                )
            })?;

        match ready_receiver.recv() {
            Ok(Ok(())) => Ok(Self {
                _runtime_directory: runtime_directory,
                shutdown,
                worker: Some(worker),
                status,
            }),
            Ok(Err(error)) => {
                let worker_result = worker
                    .join()
                    .map_err(|_| io::Error::other("Shield service worker panicked"))?;
                if let Err(worker_error) = worker_result {
                    return Err(io::Error::other(format!(
                        "{error}; Shield worker stopped with: {worker_error}"
                    )));
                }
                Err(io::Error::other(error))
            }
            Err(_) => {
                let worker_result = worker
                    .join()
                    .map_err(|_| io::Error::other("Shield service worker panicked"))?;
                match worker_result {
                    Err(error) => Err(io::Error::other(format!(
                        "Shield worker exited before reporting readiness: {error}"
                    ))),
                    Ok(()) => Err(io::Error::other(
                        "Shield worker exited before reporting readiness",
                    )),
                }
            }
        }
    }

    /// Returns the shared effective-state publication source.
    pub(crate) fn status_controller(&self) -> ShieldProtectionStatusController {
        self.status.clone()
    }

    /// Requests orderly IPC drain and Shield scan drain, then joins the worker.
    pub(crate) fn stop(&mut self) -> io::Result<()> {
        self.shutdown.store(true, Ordering::Release);
        let Some(worker) = self.worker.take() else {
            return Ok(());
        };
        worker
            .join()
            .map_err(|_| io::Error::other("Shield service worker panicked"))?
    }
}

impl Drop for ShieldServicesManager {
    fn drop(&mut self) {
        if let Err(error) = self.stop() {
            eprintln!("AureaOS: Shield shutdown incomplete: {error}");
        }
    }
}

fn shield_data_root() -> io::Result<PathBuf> {
    let data_home = match std::env::var_os("XDG_DATA_HOME") {
        Some(path) if !path.is_empty() => PathBuf::from(path),
        _ => PathBuf::from(
            std::env::var_os("HOME")
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?,
        )
        .join(".local/share"),
    };
    Ok(data_home.join("aureaos").join("security"))
}
