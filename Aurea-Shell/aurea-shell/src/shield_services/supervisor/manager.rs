// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield session supervisor
// Copyright (C) 2027 Alessandro Ceccarelli

//! Serializes Shield preference changes with the IPC and scanner lifecycle.
//!
//! The supervisor is the sole owner of durable settings and the active service
//! worker. A replacement service is never bound until the previous worker has
//! returned, which also drops its IPC server and removes the session socket.

use std::{
    io,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread::{self, JoinHandle},
};

use aurea_desktop_api::{
    application::PermissionBroker,
    security::{ShieldProtectionPreferencesController, ShieldProtectionSettings, ShieldProtectionStatusController},
};
use aurea_security::{
    ClamdClient, DenyUnverifiedPreExecutionTriggers, ShieldAuditJournal, ShieldService,
    ShieldSettingsStore,
};

use super::super::profile_configuration::ShieldProfileConfiguration;


enum SupervisorCommand {
    Reconfigure {
        settings: ShieldProtectionSettings,
        reply: mpsc::SyncSender<io::Result<()>>,
    },
    Shutdown {
        reply: mpsc::SyncSender<io::Result<()>>,
    },
}

/// Thread-safe command endpoint; the supervisor remains the sole state owner.
#[derive(Debug)]
pub(super) struct ShieldSupervisorHandle {
    commands: mpsc::Sender<SupervisorCommand>,
    worker: Option<JoinHandle<()>>,
}

impl ShieldSupervisorHandle {
    pub(super) fn start(
        socket_path: PathBuf,
        settings: ShieldSettingsStore,
        journal: Arc<ShieldAuditJournal>,
        permissions: Arc<dyn PermissionBroker>,
        status: ShieldProtectionStatusController,
        preferences: ShieldProtectionPreferencesController,
    ) -> io::Result<Self> {
        let (commands, receiver) = mpsc::channel();
        let (ready_sender, ready_receiver) = mpsc::sync_channel(1);
        let worker = thread::Builder::new()
            .name("aurea-shield-supervisor".to_owned())
            .spawn(move || {
                let mut supervisor = match ShieldSupervisor::start(
                    socket_path, settings, journal, permissions, status, preferences,
                ) {
                    Ok(supervisor) => {
                        let _ = ready_sender.send(Ok(()));
                        supervisor
                    }
                    Err(error) => {
                        let _ = ready_sender.send(Err(error.to_string()));
                        return;
                    }
                };

                while let Ok(command) = receiver.recv() {
                    match command {
                        SupervisorCommand::Reconfigure { settings, reply } => {
                            let _ = reply.send(supervisor.reconfigure(settings));
                        }
                        SupervisorCommand::Shutdown { reply } => {
                            let result = supervisor.stop();
                            let _ = reply.send(result);
                            break;
                        }
                    }
                }
            })?;

        match ready_receiver.recv() {
            Ok(Ok(())) => Ok(Self { commands, worker: Some(worker) }),
            Ok(Err(error)) => Err(io::Error::other(format!(
                "Shield supervisor startup failed: {error}"
            ))),
            Err(_) => Err(io::Error::other(
                "Shield supervisor exited before reporting readiness",
            )),
        }
    }

    pub(super) fn request_reconfigure(
        &self,
        settings: ShieldProtectionSettings,
    ) -> io::Result<mpsc::Receiver<io::Result<()>>> {
        let (reply, result) = mpsc::sync_channel(1);
        self.commands
            .send(SupervisorCommand::Reconfigure { settings, reply })
            .map_err(|_| io::Error::other("Shield supervisor is unavailable"))?;
        Ok(result)
    }

    pub(super) fn stop(&mut self) -> io::Result<()> {
        if self.worker.is_none() {
            return Ok(());
        }
        let (reply, result) = mpsc::sync_channel(1);
        let send_result = self.commands.send(SupervisorCommand::Shutdown { reply });
        let shutdown_result = match send_result {
            Ok(()) => result
                .recv()
                .map_err(|_| io::Error::other("Shield supervisor dropped the shutdown result"))?,
            Err(_) => Err(io::Error::other("Shield supervisor is unavailable")),
        };
        if let Some(worker) = self.worker.take() {
            worker
                .join()
                .map_err(|_| io::Error::other("Shield supervisor worker panicked"))?;
        }
        shutdown_result
    }
}

impl Drop for ShieldSupervisorHandle {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            let _ = self.commands.send(SupervisorCommand::Shutdown {
                reply: mpsc::sync_channel(1).0,
            });
            let _ = worker.join();
        }
    }
}

struct ActiveService {
    shutdown: Arc<AtomicBool>,
    worker: JoinHandle<io::Result<()>>,
}

/// Owns the serialized settings-to-runtime transition for one Shell session.
pub(super) struct ShieldSupervisor {
    socket_path: PathBuf,
    settings: ShieldSettingsStore,
    journal: Arc<ShieldAuditJournal>,
    permissions: Arc<dyn PermissionBroker>,
    status: ShieldProtectionStatusController,
    preferences: ShieldProtectionPreferencesController,
    active: Option<ActiveService>,
}

impl ShieldSupervisor {
    /// Starts Shield from the persisted preference and retains its state owner.
    pub(super) fn start(
        socket_path: PathBuf,
        settings: ShieldSettingsStore,
        journal: Arc<ShieldAuditJournal>,
        permissions: Arc<dyn PermissionBroker>,
        status: ShieldProtectionStatusController,
        preferences: ShieldProtectionPreferencesController,
    ) -> io::Result<Self> {
        let mut supervisor = Self {
            socket_path,
            settings,
            journal,
            permissions,
            status,
            preferences,
            active: None,
        };
        let current = supervisor.settings.settings();
        supervisor.active = Some(supervisor.spawn_service(current)?);
        Ok(supervisor)
    }

    /// Applies a new preference as one serialized stop/persist/start operation.
    ///
    /// If the replacement fails, the previous durable preference is restored
    /// and the previous service configuration is started again. If rollback
    /// also fails, the returned error reports both failures; the supervisor
    /// remains without an active worker and must not claim successful service.
    pub(super) fn reconfigure(
        &mut self,
        next: ShieldProtectionSettings,
    ) -> io::Result<()> {
        let previous = self.settings.settings();
        if previous == next {
            return Ok(());
        }

        if let Err(stop_error) = self.stop_active() {
            return match self.spawn_service(previous) {
                Ok(active) => {
                    self.active = Some(active);
                    Err(io::Error::other(format!(
                        "Shield shutdown reported an error; previous configuration restarted: {stop_error}"
                    )))
                }
                Err(restart_error) => Err(io::Error::other(format!(
                    "Shield shutdown failed: {stop_error}; previous configuration restart also failed: {restart_error}"
                ))),
            };
        }

        if let Err(persist_error) = self.settings.set(next) {
            return match self.spawn_service(previous) {
                Ok(active) => {
                    self.active = Some(active);
                    Err(io::Error::other(format!(
                        "Shield preference could not be persisted; previous configuration restored: {persist_error}"
                    )))
                }
                Err(restart_error) => Err(io::Error::other(format!(
                    "Shield preference could not be persisted: {persist_error}; previous configuration restart also failed: {restart_error}"
                ))),
            };
        }

        match self.spawn_service(next) {
            Ok(active) => {
                self.active = Some(active);
                self.preferences.publish(next);
                Ok(())
            }
            Err(start_error) => {
                let restore_result = self.settings.set(previous).map_err(|error| {
                    io::Error::other(format!(
                        "Shield preference rollback could not be persisted: {error}"
                    ))
                });
                if let Err(restore_error) = restore_result {
                    return Err(io::Error::other(format!(
                        "Shield replacement failed: {start_error}; {restore_error}"
                    )));
                }

                match self.spawn_service(previous) {
                    Ok(active) => {
                        self.active = Some(active);
                        Err(io::Error::other(format!(
                            "Shield replacement failed; previous configuration restored: {start_error}"
                        )))
                    }
                    Err(rollback_error) => Err(io::Error::other(format!(
                        "Shield replacement failed: {start_error}; previous configuration restart also failed: {rollback_error}"
                    ))),
                }
            }
        }
    }

    /// Stops the active service and joins its worker before returning.
    pub(super) fn stop(&mut self) -> io::Result<()> {
        self.stop_active()
    }

    fn spawn_service(&self, settings: ShieldProtectionSettings) -> io::Result<ActiveService> {
        let profile_configuration =
            ShieldProfileConfiguration::from_profile(settings.profile())?;
        let (scan_config, broker_policy) = profile_configuration.into_parts();

        let service = ShieldService::bind_image_catalog(
            &self.socket_path,
            scan_config,
            broker_policy,
            Arc::new(ClamdClient::new()),
            Arc::clone(&self.permissions),
            Arc::new(DenyUnverifiedPreExecutionTriggers),
            Arc::clone(&self.journal),
        )?;

        let shutdown = Arc::new(AtomicBool::new(false));
        let worker_shutdown = Arc::clone(&shutdown);
        let worker_status = self.status.clone();
        let (ready_sender, ready_receiver) = mpsc::sync_channel(1);
        let worker = thread::Builder::new()
            .name("aurea-shield-service".to_owned())
            .spawn(move || {
                service.run_until_with_status_and_ready(
                    settings,
                    worker_shutdown,
                    worker_status,
                    |result| {
                        let _ = ready_sender.send(result);
                    },
                )
            })?;

        match ready_receiver.recv() {
            Ok(Ok(())) => Ok(ActiveService { shutdown, worker }),
            Ok(Err(error)) => {
                let worker_result = worker
                    .join()
                    .map_err(|_| io::Error::other("Shield service worker panicked"))?;
                match worker_result {
                    Ok(()) => Err(io::Error::other(error)),
                    Err(worker_error) => Err(io::Error::other(format!(
                        "{error}; Shield worker stopped with: {worker_error}"
                    ))),
                }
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

    fn stop_active(&mut self) -> io::Result<()> {
        let Some(active) = self.active.take() else {
            return Ok(());
        };
        active.shutdown.store(true, Ordering::Release);
        active
            .worker
            .join()
            .map_err(|_| io::Error::other("Shield service worker panicked"))?
    }
}

impl Drop for ShieldSupervisor {
    fn drop(&mut self) {
        if let Err(error) = self.stop_active() {
            eprintln!("AureaOS: Shield supervisor shutdown incomplete: {error}");
        }
    }
}
