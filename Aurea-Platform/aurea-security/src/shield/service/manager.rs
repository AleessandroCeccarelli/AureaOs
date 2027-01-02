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
    sync::{Arc, atomic::AtomicBool},
};

use aurea_desktop_api::application::PermissionBroker;
use aurea_desktop_api::security::ShieldProtectionSettings;

use crate::{
    BrokerEventRecorder, ClamdClient, PermissionBrokerScanAuthorizer, ScanCoordinator,
    ScanCoordinatorConfig, ScanEventRecorder, ScanPeerApplicationResolver, ScanTriggerAuthorizer,
    ShieldAuditJournal, ShieldBrokerPolicy, ShieldIpcServer, ShieldRuntime, ShieldScanBroker,
    ScanObjectRegistry, SystemdShieldRuntime,
};

/// Owns the fully composed Shield IPC and scanner lifecycle.
pub struct ShieldService {
    server: ShieldIpcServer,
    runtime: SystemdShieldRuntime,
}

impl ShieldService {
    /// Builds the production-shaped service graph and binds its private socket.
    ///
    /// The caller must supply the exact session-wide PermissionBroker,
    /// authenticated Unix peer resolver, authoritative trigger validator and
    /// already-open durable Shield audit journal. Missing dependencies are
    /// not replaced with test allow-lists or in-memory audit fallbacks.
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

        let broker_recorder: Arc<dyn BrokerEventRecorder> = journal;
        let broker = Arc::new(ShieldScanBroker::new_with_trigger_authorizer(
            registry,
            coordinator.clone(),
            broker_policy,
            trigger_authorizer,
            Some(broker_recorder),
        ));
        let server = ShieldIpcServer::bind(socket_path, broker)
            .map_err(|error| io::Error::other(format!("Shield IPC socket bind failed: {error}")))?;
        let runtime = SystemdShieldRuntime::connect(coordinator)
            .map_err(|error| io::Error::other(format!("Shield runtime connection failed: {error:?}")))?;

        Ok(Self { server, runtime })
    }

    /// Activates ClamD, serves authenticated clients, then drains and deactivates.
    ///
    /// The service returns only after active IPC connections have been stopped
    /// and the scan coordinator has drained before any Shield-owned ClamD stop.
    pub fn run_until(
        &self,
        settings: ShieldProtectionSettings,
        shutdown: &AtomicBool,
    ) -> io::Result<()> {
        if let Err(degradation) = self.runtime.activate(settings) {
            // Activation may have started ClamD before a later health check
            // failed. Roll back through the same drain/ownership-aware path.
            return match self.runtime.deactivate() {
                Ok(()) => Err(io::Error::other(format!(
                    "Shield activation failed: {degradation:?}"
                ))),
                Err(rollback) => Err(io::Error::other(format!(
                    "Shield activation failed: {degradation:?}; rollback also failed: {rollback:?}"
                ))),
            };
        }

        let serve_result = self.server.serve_until(shutdown);
        let deactivate_result = self.runtime.deactivate().map_err(|degradation| {
            io::Error::other(format!("Shield deactivation failed: {degradation:?}"))
        });

        serve_result.and(deactivate_result)
    }
}
