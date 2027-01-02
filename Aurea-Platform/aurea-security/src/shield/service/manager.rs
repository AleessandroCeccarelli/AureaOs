// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield service composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Single trusted composition owner for the Shield scan service.
//!
//! The manager binds the socket transport to the session-wide permission
//! authority, bounded scan coordinator and durable audit journal. It accepts
//! no caller identity from the IPC wire and exposes no UID-only production
//! authorization fallback.

use std::{
    io,
    path::Path,
    sync::{Arc, atomic::AtomicBool, mpsc},
    thread,
    time::Duration,
};

use aurea_desktop_api::application::PermissionBroker;
use aurea_desktop_api::security::{
    ShieldProtectionDegradation, ShieldProtectionSettings, ShieldProtectionState,
    ShieldProtectionStatusController,
};

use crate::{
    BrokerEventRecorder, ClamdClient, PermissionBrokerScanAuthorizer, ScanCoordinator,
    ScanCoordinatorConfig, ScanEventRecorder, ScanPeerApplicationResolver, ScanTriggerAuthorizer,
    ShieldAuditJournal, ShieldBrokerPolicy, ShieldDependencyHealthMonitor, ShieldIpcServer,
    ShieldProtectionEventRecorder, ShieldRuntime, ShieldScanBroker, ScanObjectRegistry,
    SystemdShieldRuntime,
};

/// Owns the fully composed Shield IPC and scanner lifecycle.
pub struct ShieldService {
    server: ShieldIpcServer,
    runtime: Arc<SystemdShieldRuntime>,
    journal: Arc<ShieldAuditJournal>,
}

impl ShieldService {
    /// Builds the production-shaped service graph and binds its private socket.
    ///
    /// The caller must supply the exact session-wide PermissionBroker,
    /// authenticated Unix peer resolver, authoritative trigger validator and
    /// already-open durable Shield audit journal. Missing dependencies are
    /// not replaced with test allow-lists or in-memory audit fallbacks.
    ///
    /// `permissions` must be a direct trusted handle to the same session-wide
    /// broker authority used by Shell. This composition currently requires the
    /// caller and broker to share a trusted process boundary; an ordinary
    /// application-facing D-Bus proxy is not equivalent because its sender
    /// would be Shield, not the original Unix-socket peer. A cross-process
    /// deployment must first provide a separately authenticated contract that
    /// binds the pinned process instance and resolved application/session to
    /// each operation-time grant check.
    #[allow(clippy::too_many_arguments)]
    pub fn bind(
        socket_path: impl AsRef<Path>,
        scan_config: ScanCoordinatorConfig,
        broker_policy: ShieldBrokerPolicy,
        clamd: Arc<ClamdClient>,
        peer_resolver: Box<dyn ScanPeerApplicationResolver>,
        permissions: Arc<dyn PermissionBroker>,
        trigger_authorizer: Arc<dyn ScanTriggerAuthorizer>,
        journal: Arc<ShieldAuditJournal>,
    ) -> io::Result<Self> {
        let registry = Arc::new(ScanObjectRegistry::new());
        let scan_authorizer = Arc::new(PermissionBrokerScanAuthorizer::new(
            peer_resolver,
            permissions,
        ));
        let scan_authorizer: Arc<dyn crate::ScanAuthorizer> = scan_authorizer;
        let scan_recorder: Arc<dyn ScanEventRecorder> = journal.clone();
        let coordinator = Arc::new(ScanCoordinator::new_with_event_recorder(
            scan_config,
            clamd,
            registry.clone(),
            scan_authorizer,
            scan_recorder,
        )?);

        let broker_recorder: Arc<dyn BrokerEventRecorder> = journal.clone();
        let broker = Arc::new(ShieldScanBroker::new_with_trigger_authorizer(
            registry,
            coordinator.clone(),
            broker_policy,
            trigger_authorizer,
            Some(broker_recorder),
        ));
        let server = ShieldIpcServer::bind(socket_path, broker)
            .map_err(|error| io::Error::other(format!("Shield IPC socket bind failed: {error}")))?;
        // Dependency-health transitions must use the same durable journal
        // as scan and broker events. Without this monitor, the runtime could
        // observe failures without recording the corresponding security state.
        let health = Arc::new(ShieldDependencyHealthMonitor::new(journal.clone()));
        let runtime = Arc::new(
            SystemdShieldRuntime::connect_with_health_monitor(coordinator, health)
                .map_err(|error| io::Error::other(format!("Shield runtime connection failed: {error:?}")))?,
        );

        Ok(Self { server, runtime, journal })
    }

    /// Builds the service with the protected AureaOS image catalog as its
    /// peer identity source. Only first-party image-installed applications
    /// represented by that manifest can be attributed; other package sources
    /// remain denied until a trusted catalog backend is supplied explicitly.
    #[allow(clippy::too_many_arguments)]
    pub fn bind_image_catalog(
        socket_path: impl AsRef<Path>,
        scan_config: ScanCoordinatorConfig,
        broker_policy: ShieldBrokerPolicy,
        clamd: Arc<ClamdClient>,
        permissions: Arc<dyn PermissionBroker>,
        trigger_authorizer: Arc<dyn ScanTriggerAuthorizer>,
        journal: Arc<ShieldAuditJournal>,
    ) -> io::Result<Self> {
        let peer_resolver = crate::UnixPeerScanApplicationResolver::open_image_catalog()?;
        Self::bind(
            socket_path,
            scan_config,
            broker_policy,
            clamd,
            Box::new(peer_resolver),
            permissions,
            trigger_authorizer,
            journal,
        )
    }

    /// Validates ClamD health, serves authenticated clients, then drains scans.
    ///
    /// ClamD is provisioned and lifecycle-managed by the system service layer.
    /// Shield only opens scan admission after its prerequisites are healthy and
    /// drains its own work when the session service stops.
    pub fn run_until(
        &self,
        settings: ShieldProtectionSettings,
        shutdown: Arc<AtomicBool>,
    ) -> io::Result<()> {
        self.run_until_with_ready(settings, shutdown, |_| {})
    }

    /// Validates Shield prerequisites and reports readiness before serving IPC.
    ///
    /// The readiness callback is invoked exactly once: with `Ok(())` only
    /// after ClamD availability and health checks succeed, or with the startup
    /// error after activation rollback has been attempted. It is intended for
    /// an owning service manager that must not advertise startup prematurely.
    pub fn run_until_with_ready(
        &self,
        settings: ShieldProtectionSettings,
        shutdown: Arc<AtomicBool>,
        ready: impl FnOnce(Result<(), String>),
    ) -> io::Result<()> {
        self.run_until_with_status_and_ready(
            settings,
            shutdown,
            ShieldProtectionStatusController::new(),
            ready,
        )
    }

    /// Runs Shield while publishing only confirmed effective-state transitions.
    pub fn run_until_with_status_and_ready(
        &self,
        settings: ShieldProtectionSettings,
        shutdown: Arc<AtomicBool>,
        status: ShieldProtectionStatusController,
        ready: impl FnOnce(Result<(), String>),
    ) -> io::Result<()> {
        status.publish(ShieldProtectionState::Starting);

        // A disabled user preference is a healthy, intentionally inactive
        // posture. Do not pass through the enabled activation path: its
        // successful no-op deactivation must never be reported as Active.
        if !settings.is_enabled() {
            if let Err(degradation) = self.runtime.deactivate() {
                let state = ShieldProtectionState::Degraded(degradation);
                status.publish(state);
                ready(Err(format!("Shield disabled-state reconciliation failed: {degradation:?}")));
                return Err(io::Error::other(format!(
                    "Shield disabled-state reconciliation failed: {degradation:?}"
                )));
            }
            if let Err(error) = self.journal.record_protection_transition(
                ShieldProtectionState::Starting,
                ShieldProtectionState::Disabled,
            ) {
                status.publish(ShieldProtectionState::Degraded(
                    ShieldProtectionDegradation::AuditEventLoss,
                ));
                let startup_error = io::Error::other(format!(
                    "Shield disabled state could not be journaled: {error}"
                ));
                ready(Err(startup_error.to_string()));
                return Err(startup_error);
            }

            status.publish(ShieldProtectionState::Disabled);
            ready(Ok(()));
            return self.server.serve_until(&shutdown);
        }

        if let Err(degradation) = self.runtime.activate(settings) {
            // ClamD is system-owned; rollback closes Shield admission and
            // drains only Shield-owned scan work.
            let error = match self.runtime.deactivate() {
                Ok(()) => io::Error::other(format!(
                    "Shield activation failed: {degradation:?}"
                )),
                Err(rollback) => io::Error::other(format!(
                    "Shield activation failed: {degradation:?}; rollback also failed: {rollback:?}"
                )),
            };
            status.publish(ShieldProtectionState::Degraded(degradation));
            ready(Err(error.to_string()));
            return Err(error);
        }

        // Persist the effective protection posture before readiness is
        // advertised. A scanner can be healthy while the state journal is
        // unavailable; that must never become an apparently successful start.
        if let Err(error) = self.journal.record_protection_transition(
            ShieldProtectionState::Starting,
            ShieldProtectionState::Active,
        ) {
            let rollback = self.runtime.deactivate();
            let startup_error = match rollback {
                Ok(()) => io::Error::other(format!(
                    "Shield active state could not be journaled: {error}"
                )),
                Err(degradation) => io::Error::other(format!(
                    "Shield active state could not be journaled: {error}; rollback failed: {degradation:?}"
                )),
            };
            ready(Err(startup_error.to_string()));
            return Err(startup_error);
        }

        status.publish(ShieldProtectionState::Active);
        let effective_state = Arc::new(std::sync::Mutex::new(ShieldProtectionState::Active));
        let audit_transition_failed = Arc::new(std::sync::atomic::AtomicBool::new(false));

        // Revalidate scanner health away from the IPC accept loop. Systemd
        // D-Bus and ClamD checks are synchronous and may block; keeping them on
        // a dedicated, joined worker prevents a slow dependency from starving
        // new local IPC accepts. Runtime lifecycle transitions are serialized
        // by SystemdShieldRuntime.
        let (health_stop, health_stopped) = mpsc::channel::<()>();
        let runtime = Arc::clone(&self.runtime);
        let journal = Arc::clone(&self.journal);
        let effective_state_worker = Arc::clone(&effective_state);
        let audit_transition_failed_worker = Arc::clone(&audit_transition_failed);
        let shutdown_requested = Arc::clone(&shutdown);
        let health_worker = match thread::Builder::new()
            .name("aurea-shield-health".to_owned())
            .spawn(move || {
                // Revalidation and effective-state journaling are one ordered
                // operation. A failed state write closes admission and asks
                // the owning service loop to stop; it is never just a log line.
                loop {
                    match health_stopped.recv_timeout(Duration::from_secs(5)) {
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            if shutdown_requested.load(std::sync::atomic::Ordering::Acquire) {
                                break;
                            }

                            let next_state = match runtime.activate(settings) {
                                Ok(()) => ShieldProtectionState::Active,
                                Err(reason) => ShieldProtectionState::Degraded(reason),
                            };

                            if shutdown_requested
                                .load(std::sync::atomic::Ordering::Acquire)
                            {
                                let _ = runtime.deactivate();
                                break;
                            }

                            let mut current_state = effective_state_worker
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner);
                            if *current_state != next_state {
                                if let Err(error) =
                                    journal.record_protection_transition(*current_state, next_state)
                                {
                                    eprintln!(
                                        "AureaOS: Shield state journal failed; closing scan admission: {error}"
                                    );
                                    audit_transition_failed_worker.store(
                                        true,
                                        std::sync::atomic::Ordering::Release,
                                    );
                                    shutdown_requested.store(
                                        true,
                                        std::sync::atomic::Ordering::Release,
                                    );
                                    let _ = runtime.deactivate();
                                    break;
                                }
                                *current_state = next_state;
                                status.publish(next_state);
                                match next_state {
                                    ShieldProtectionState::Active => {
                                        eprintln!("AureaOS: Shield protection recovered");
                                    }
                                    ShieldProtectionState::Degraded(reason) => {
                                        eprintln!("AureaOS: Shield protection degraded: {reason:?}");
                                    }
                                    _ => {}
                                }
                            }
                        }
                        Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                }
            }) {
            Ok(worker) => worker,
            Err(error) => {
                let rollback = self.runtime.deactivate();
                let final_state = if rollback.is_ok() {
                    ShieldProtectionState::Disabled
                } else {
                    ShieldProtectionState::Degraded(ShieldProtectionDegradation::ShutdownIncomplete)
                };
                let state_record = self
                    .journal
                    .record_protection_transition(ShieldProtectionState::Active, final_state);
                let startup_error = match (rollback, state_record) {
                    (Ok(()), Ok(())) => error,
                    (Err(degradation), Ok(())) => io::Error::other(format!(
                        "Shield health worker creation failed: {error}; activation rollback also failed: {degradation:?}"
                    )),
                    (Ok(()), Err(journal_error)) => io::Error::other(format!(
                        "Shield health worker creation failed: {error}; shutdown state journal failed: {journal_error}"
                    )),
                    (Err(degradation), Err(journal_error)) => io::Error::other(format!(
                        "Shield health worker creation failed: {error}; activation rollback also failed: {degradation:?}; shutdown state journal failed: {journal_error}"
                    )),
                };
                ready(Err(startup_error.to_string()));
                return Err(startup_error);
            }
        };

        // Readiness is published only after every required service worker
        // has started successfully; otherwise the owner could advertise a
        // healthy service whose periodic protection monitor does not exist.
        ready(Ok(()));
        let serve_result = self.server.serve_until(&shutdown);
        let _ = health_stop.send(());
        let health_join_result = health_worker.join().map_err(|_| {
            io::Error::other("Shield dependency-health worker panicked")
        });
        let deactivate_result = self.runtime.deactivate().map_err(|degradation| {
            io::Error::other(format!("Shield deactivation failed: {degradation:?}"))
        });

        let previous_state = *effective_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let final_state = if audit_transition_failed.load(std::sync::atomic::Ordering::Acquire) {
            ShieldProtectionState::Degraded(ShieldProtectionDegradation::AuditEventLoss)
        } else if deactivate_result.is_ok() {
            ShieldProtectionState::Disabled
        } else {
            ShieldProtectionState::Degraded(ShieldProtectionDegradation::ShutdownIncomplete)
        };
        let state_record_result = self
            .journal
            .record_protection_transition(previous_state, final_state)
            .map_err(|error| {
                io::Error::other(format!("Shield final state could not be journaled: {error}"))
            });
        if state_record_result.is_ok() {
            status.publish(final_state);
        } else {
            // The final posture cannot be advertised as verified when its
            // durable transition record is missing.
            status.publish(ShieldProtectionState::Degraded(
                ShieldProtectionDegradation::AuditEventLoss,
            ));
        }

        serve_result
            .and(health_join_result)
            .and(deactivate_result)
            .and(state_record_result)
    }
}
