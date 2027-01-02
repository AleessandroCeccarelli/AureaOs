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
use aurea_desktop_api::security::ShieldProtectionSettings;

use crate::{
    BrokerEventRecorder, ClamdClient, PermissionBrokerScanAuthorizer, ScanCoordinator,
    ScanCoordinatorConfig, ScanEventRecorder, ScanPeerApplicationResolver, ScanTriggerAuthorizer,
    ShieldAuditJournal, ShieldBrokerPolicy, ShieldDependencyHealthMonitor, ShieldIpcServer,
    ShieldRuntime, ShieldScanBroker, ScanObjectRegistry, SystemdShieldRuntime,
};

/// Owns the fully composed Shield IPC and scanner lifecycle.
pub struct ShieldService {
    server: ShieldIpcServer,
    runtime: Arc<SystemdShieldRuntime>,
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

        Ok(Self { server, runtime })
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
            ready(Err(error.to_string()));
            return Err(error);
        }

        // Revalidate scanner health away from the IPC accept loop. Systemd
        // D-Bus and ClamD checks are synchronous and may block; keeping them on
        // a dedicated, joined worker prevents a slow dependency from starving
        // new local IPC accepts. Runtime lifecycle transitions are serialized
        // by SystemdShieldRuntime.
        let (health_stop, health_stopped) = mpsc::channel::<()>();
        let runtime = Arc::clone(&self.runtime);
        let shutdown_requested = Arc::clone(&shutdown);
        let health_worker = match thread::Builder::new()
            .name("aurea-shield-health".to_owned())
            .spawn(move || {
                // Keep the service recoverable while making every protection
                // degradation visible. Emit only state transitions so a
                // persistent scanner outage cannot flood the session log.
                // The external shutdown flag is checked both before and after
                // each potentially blocking activation. This prevents a
                // health tick already in flight from reopening scan admission
                // after the owner has requested service shutdown.
                let mut last_degradation: Option<String> = None;
                loop {
                    match health_stopped.recv_timeout(Duration::from_secs(5)) {
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            if shutdown_requested.load(std::sync::atomic::Ordering::Acquire) {
                                break;
                            }

                            match runtime.activate(settings) {
                                Ok(()) => {
                                    if shutdown_requested
                                        .load(std::sync::atomic::Ordering::Acquire)
                                    {
                                        let _ = runtime.deactivate();
                                        break;
                                    }
                                    if last_degradation.take().is_some() {
                                        eprintln!("AureaOS: Shield dependency health recovered");
                                    }
                                }
                                Err(degradation) => {
                                    let current = format!("{degradation:?}");
                                    if last_degradation.as_deref() != Some(current.as_str()) {
                                        eprintln!(
                                            "AureaOS: Shield protection degraded: {current}"
                                        );
                                        last_degradation = Some(current);
                                    }
                                    if shutdown_requested
                                        .load(std::sync::atomic::Ordering::Acquire)
                                    {
                                        let _ = runtime.deactivate();
                                        break;
                                    }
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
                let startup_error = match rollback {
                    Ok(()) => error,
                    Err(degradation) => io::Error::other(format!(
                        "Shield health worker creation failed: {error}; activation rollback also failed: {degradation:?}"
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

        serve_result.and(health_join_result).and(deactivate_result)
    }
}
