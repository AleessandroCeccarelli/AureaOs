// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Clipboard IPC
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;
use crate::ipc::UnixClipboardApplication;
use aurea_desktop_api::{
    application::{
        ApplicationCapability, ApplicationId, AuthenticatedApplication,
        AuthenticatedUnixCallerResolver, CapabilityRequest, IdentityResolutionError,
        InstalledApplicationIdentity, InstalledUnixApplicationResolver, PermissionBroker,
        PermissionBrokerError, PermissionDecision, PermissionGrantId, PermissionGrantRecord,
        UnixPeerCredentials, UnixPeerSessionProvider,
    },
    clipboard::{ApplicationClipboardTextExt, ClipboardContentClassification, ClipboardProvider},
};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

struct TestSessionProvider;

impl UnixPeerSessionProvider for TestSessionProvider {
    fn session_for_peer(
        &self,
        _credentials: UnixPeerCredentials,
    ) -> Result<String, IdentityResolutionError> {
        Ok("test-session".to_owned())
    }
}

struct TestApplicationResolver;

impl InstalledUnixApplicationResolver for TestApplicationResolver {
    fn resolve_process(
        &self,
        _credentials: UnixPeerCredentials,
        _session_id: &str,
    ) -> Result<InstalledApplicationIdentity, IdentityResolutionError> {
        Ok(InstalledApplicationIdentity {
            application_id: ApplicationId::new("com.aurea.clipboard-ipc-test").unwrap(),
            declared_capabilities: vec![
                ApplicationCapability::ClipboardWrite,
                ApplicationCapability::ClipboardRead,
            ],
        })
    }
}

struct TestPermissionBroker;

impl PermissionBroker for TestPermissionBroker {
    fn request_capability(
        &self,
        _caller: &AuthenticatedApplication,
        _request: CapabilityRequest,
    ) -> Result<PermissionDecision, PermissionBrokerError> {
        Ok(PermissionDecision::Granted)
    }

    fn has_active_grant(
        &self,
        _caller: &AuthenticatedApplication,
        capability: ApplicationCapability,
    ) -> Result<bool, PermissionBrokerError> {
        Ok(matches!(
            capability,
            ApplicationCapability::ClipboardWrite | ApplicationCapability::ClipboardRead
        ))
    }

    fn list_grants(
        &self,
        _caller: &AuthenticatedApplication,
    ) -> Result<Vec<PermissionGrantRecord>, PermissionBrokerError> {
        Ok(Vec::new())
    }

    fn revoke_grant(
        &self,
        _caller: &AuthenticatedApplication,
        _grant_id: PermissionGrantId,
    ) -> Result<(), PermissionBrokerError> {
        Err(PermissionBrokerError::GrantNotFound)
    }

    fn end_session(
        &self,
        _caller: &AuthenticatedApplication,
    ) -> Result<u64, PermissionBrokerError> {
        Ok(0)
    }
}

static NEXT_RUNTIME_DIRECTORY: AtomicU64 = AtomicU64::new(0);

fn private_runtime_directory() -> PathBuf {
    // AF_UNIX sun_path is limited to 108 bytes on Linux. Keep test socket
    // paths short regardless of the test runner's long thread names or TMPDIR.
    let sequence = NEXT_RUNTIME_DIRECTORY.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("ac-{}-{sequence}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    path
}

#[test]
fn runtime_serves_authenticated_application_writes_and_cleans_up_socket() {
    let directory = private_runtime_directory();
    let socket = directory.join("clipboard.sock");
    let service = Arc::new(ClipboardService::new());
    let resolver = Arc::new(AuthenticatedUnixCallerResolver::new(
        Box::new(TestSessionProvider),
        Box::new(TestApplicationResolver),
    ));
    let permissions: Arc<dyn PermissionBroker> = Arc::new(TestPermissionBroker);

    let runtime = ClipboardIpcRuntime::start(&socket, Arc::clone(&service), resolver, permissions)
        .expect("IPC listener should start in a private runtime directory");

    let application = UnixClipboardApplication::new(&socket);
    application
        .write_text(
            "AureaOS shared Clipboard",
            ClipboardContentClassification::General,
        )
        .expect("authenticated application should publish text through IPC");

    let offer = ClipboardProvider::snapshot(service.as_ref())
        .offer
        .expect("the shared service should own the published offer");
    assert!(
        offer
            .mime_types()
            .iter()
            .any(|mime| mime.as_str() == "text/plain;charset=utf-8")
    );

    drop(application);
    runtime
        .shutdown()
        .expect("IPC listener should stop cleanly");
    assert!(!socket.exists());
    fs::remove_dir_all(directory).unwrap();
}

#[path = "ipc_app_to_app_tests.rs"]
mod app_to_app;
