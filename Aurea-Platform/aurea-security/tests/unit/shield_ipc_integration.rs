// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield IPC integration tests
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::{
    ClamdClient, ScanCoordinator, ScanCoordinatorConfig, ScanObjectRegistry, ScanUidAllowList,
    ShieldBrokerPolicy, ShieldIpcClient, ShieldIpcServer, ShieldScanBroker,
};
use aurea_desktop_api::security::{
    ScanResourceBudget, ScanSignatureId, ScanTrigger, ShieldScanOutcome, ShieldScanService,
};
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    os::fd::AsFd,
    os::unix::net::UnixListener,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

const EICAR: &[u8] = b"X5O!P%@AP[4\\PZX54(P^)7CC)7}$EICAR-STANDARD-ANTIVIRUS-TEST-FILE!$H+H*";

fn unique_path(label: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
    std::env::temp_dir().join(format!(
        "aurea-shield-{label}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}

fn budget() -> ScanResourceBudget {
    ScanResourceBudget::new(
        5_000,
        30_000,
        32 * 1024 * 1024,
        1024 * 1024,
        1024 * 1024,
        8,
        1,
    )
    .expect("valid test budget")
}

fn fake_clamd(path: &std::path::Path) -> thread::JoinHandle<()> {
    let listener = UnixListener::bind(path).expect("fake ClamD binds");
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("broker connects");
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("read timeout");
        let mut command = Vec::new();
        loop {
            let mut byte = [0_u8; 1];
            stream.read_exact(&mut byte).expect("command");
            if byte[0] == 0 {
                break;
            }
            command.push(byte[0]);
        }
        assert_eq!(command, b"zINSTREAM");
        let mut received = Vec::new();
        loop {
            let mut length = [0_u8; 4];
            stream.read_exact(&mut length).expect("chunk length");
            let length = u32::from_be_bytes(length) as usize;
            if length == 0 {
                break;
            }
            assert!(received.len() + length <= 1024 * 1024);
            let start = received.len();
            received.resize(start + length, 0);
            stream
                .read_exact(&mut received[start..])
                .expect("chunk data");
        }
        assert_eq!(received, EICAR);
        stream
            .write_all(b"stream: Eicar-Test-Signature FOUND\0")
            .expect("verdict");
    })
}

fn start_broker(
    clamd_path: &std::path::Path,
    broker_path: &std::path::Path,
    allowed_uid: u32,
) -> (
    Arc<ScanObjectRegistry>,
    Arc<ScanCoordinator>,
    ShieldIpcServer,
) {
    let registry = Arc::new(ScanObjectRegistry::new());
    let coordinator = Arc::new(
        ScanCoordinator::new(
            ScanCoordinatorConfig::new(4, 8).expect("coordinator config"),
            Arc::new(ClamdClient::with_socket_path(clamd_path)),
            registry.clone(),
            Arc::new(ScanUidAllowList::new([allowed_uid])),
        )
        .expect("coordinator starts"),
    );
    assert!(coordinator.resume_admission());
    let broker = Arc::new(ShieldScanBroker::new(
        registry.clone(),
        coordinator.clone(),
        ShieldBrokerPolicy::new(budget()),
    ));
    let server = ShieldIpcServer::bind(broker_path, broker).expect("broker binds");
    (registry, coordinator, server)
}

fn serve(server: ShieldIpcServer) -> (Arc<AtomicBool>, thread::JoinHandle<()>) {
    let shutdown = Arc::new(AtomicBool::new(false));
    let thread_shutdown = shutdown.clone();
    let worker = thread::spawn(move || {
        server.serve_until(&thread_shutdown).expect("server stops");
        drop(server);
    });
    thread::sleep(Duration::from_millis(30));
    (shutdown, worker)
}

fn test_object() -> (PathBuf, File) {
    let path = unique_path("object");
    std::fs::write(&path, EICAR).expect("write sample");
    let file = OpenOptions::new()
        .read(true)
        .open(&path)
        .expect("open read-only");
    (path, file)
}

#[test]
fn descriptor_crosses_ipc_broker_and_instream_and_is_revoked() {
    let clamd_path = unique_path("clamd.sock");
    let broker_path = unique_path("broker.sock");
    let clamd_worker = fake_clamd(&clamd_path);
    // SAFETY: geteuid has no preconditions and does not dereference pointers.
    let current_uid = unsafe { nix::libc::geteuid() };
    let (registry, coordinator, server) = start_broker(&clamd_path, &broker_path, current_uid);
    let (shutdown, broker_worker) = serve(server);
    let (object_path, object) = test_object();
    let result = ShieldIpcClient::with_socket_path(&broker_path)
        .scan_open_file(object.as_fd(), ScanTrigger::ExplicitUserRequest)
        .expect("authorized scan");
    assert_eq!(
        result,
        ShieldScanOutcome::ThreatDetected {
            signature_id: ScanSignatureId::new("Eicar-Test-Signature").unwrap()
        }
    );
    assert_eq!(registry.len().expect("registry state"), 0);
    drop(object);
    assert!(coordinator.pause_and_drain(Duration::from_secs(2)));
    shutdown.store(true, Ordering::Release);
    broker_worker.join().expect("broker thread");
    clamd_worker.join().expect("fake ClamD thread");
    std::fs::remove_file(object_path).expect("remove sample");
    std::fs::remove_file(clamd_path).expect("remove ClamD socket");
}

fn fake_clamd_repeated(path: &std::path::Path, scans: usize) -> thread::JoinHandle<()> {
    let listener = UnixListener::bind(path).expect("fake ClamD binds");
    thread::spawn(move || {
        for _ in 0..scans {
            let (mut stream, _) = listener.accept().expect("broker connects");
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .expect("read timeout");
            let mut command = Vec::new();
            loop {
                let mut byte = [0_u8; 1];
                stream.read_exact(&mut byte).expect("command");
                if byte[0] == 0 {
                    break;
                }
                command.push(byte[0]);
            }
            assert_eq!(command, b"zINSTREAM");
            let mut received = Vec::new();
            loop {
                let mut length = [0_u8; 4];
                stream.read_exact(&mut length).expect("chunk length");
                let length = u32::from_be_bytes(length) as usize;
                if length == 0 {
                    break;
                }
                assert!(received.len() + length <= 1024 * 1024);
                let start = received.len();
                received.resize(start + length, 0);
                stream
                    .read_exact(&mut received[start..])
                    .expect("chunk data");
            }
            assert_eq!(received, EICAR);
            stream.write_all(b"stream: OK\0").expect("clean verdict");
        }
    })
}

#[test]
fn repeated_daily_scans_release_every_registered_descriptor() {
    const SCAN_COUNT: usize = 8;
    let clamd_path = unique_path("repeated-clamd.sock");
    let broker_path = unique_path("repeated-broker.sock");
    let clamd_worker = fake_clamd_repeated(&clamd_path, SCAN_COUNT);
    // SAFETY: geteuid has no preconditions and does not dereference pointers.
    let current_uid = unsafe { nix::libc::geteuid() };
    let (registry, coordinator, server) = start_broker(&clamd_path, &broker_path, current_uid);
    let (shutdown, broker_worker) = serve(server);
    let (object_path, object) = test_object();
    let client = ShieldIpcClient::with_socket_path(&broker_path);

    for _ in 0..SCAN_COUNT {
        assert_eq!(
            client
                .scan_open_file(object.as_fd(), ScanTrigger::ExplicitUserRequest)
                .expect("repeated authorized scan"),
            ShieldScanOutcome::Clean
        );
        assert_eq!(
            registry.len().expect("registry state after scan"),
            0,
            "completed scans must revoke their registered descriptors"
        );
    }

    drop(object);
    assert!(coordinator.pause_and_drain(Duration::from_secs(2)));
    shutdown.store(true, Ordering::Release);
    broker_worker.join().expect("broker thread");
    clamd_worker.join().expect("fake ClamD thread");
    std::fs::remove_file(object_path).expect("remove sample");
    std::fs::remove_file(clamd_path).expect("remove ClamD socket");
}

#[test]
fn unauthorized_peer_is_rejected_before_descriptor_registration() {
    let clamd_path = unique_path("unused-clamd.sock");
    let broker_path = unique_path("denied-broker.sock");
    // SAFETY: geteuid has no preconditions and does not dereference pointers.
    let denied_uid = unsafe { nix::libc::geteuid() }.wrapping_add(1);
    let (registry, coordinator, server) = start_broker(&clamd_path, &broker_path, denied_uid);
    let (shutdown, broker_worker) = serve(server);
    let (object_path, object) = test_object();
    let result = ShieldIpcClient::with_socket_path(&broker_path)
        .scan_open_file(object.as_fd(), ScanTrigger::ExplicitUserRequest);
    assert_eq!(
        result.expect_err("peer denied").kind(),
        std::io::ErrorKind::PermissionDenied
    );
    assert_eq!(registry.len().expect("registry state"), 0);
    drop(object);
    assert!(coordinator.pause_and_drain(Duration::from_secs(2)));
    shutdown.store(true, Ordering::Release);
    broker_worker.join().expect("broker thread");
    std::fs::remove_file(object_path).expect("remove sample");
}

/// A daemon that accepts a complete INSTREAM upload and then disappears without
/// returning a verdict. The broker must never translate this into Clean.
fn fake_clamd_disconnect_after_upload(path: &std::path::Path) -> thread::JoinHandle<()> {
    let listener = UnixListener::bind(path).expect("fake ClamD binds");
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("broker connects");
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("read timeout");
        let mut command = Vec::new();
        loop {
            let mut byte = [0_u8; 1];
            stream.read_exact(&mut byte).expect("INSTREAM command");
            if byte[0] == 0 {
                break;
            }
            command.push(byte[0]);
        }
        assert_eq!(command, b"zINSTREAM");
        loop {
            let mut length = [0_u8; 4];
            stream.read_exact(&mut length).expect("chunk length");
            let length = u32::from_be_bytes(length) as usize;
            if length == 0 {
                break;
            }
            let mut chunk = vec![0_u8; length];
            stream.read_exact(&mut chunk).expect("chunk data");
        }
        // Drop the socket without a NUL-terminated ClamD verdict.
    })
}

#[test]
fn clamd_disconnect_after_upload_is_never_reported_as_clean() {
    let clamd_path = unique_path("disconnect-clamd.sock");
    let broker_path = unique_path("disconnect-broker.sock");
    let clamd_worker = fake_clamd_disconnect_after_upload(&clamd_path);
    // SAFETY: geteuid has no preconditions and does not dereference pointers.
    let current_uid = unsafe { nix::libc::geteuid() };
    let (registry, coordinator, server) = start_broker(&clamd_path, &broker_path, current_uid);
    let (shutdown, broker_worker) = serve(server);
    let (object_path, object) = test_object();

    let result = ShieldIpcClient::with_socket_path(&broker_path)
        .scan_open_file(object.as_fd(), ScanTrigger::ExplicitUserRequest);
    assert!(
        result.is_err(),
        "a daemon disconnect without a verdict must not become a successful clean scan"
    );
    assert_eq!(
        registry.len().expect("registry state after daemon failure"),
        0,
        "the broker must revoke the registered descriptor after transport failure"
    );

    drop(object);
    assert!(coordinator.pause_and_drain(Duration::from_secs(2)));
    shutdown.store(true, Ordering::Release);
    broker_worker.join().expect("broker thread");
    clamd_worker.join().expect("fake ClamD thread");
    std::fs::remove_file(object_path).expect("remove sample");
    std::fs::remove_file(clamd_path).expect("remove ClamD socket");
}

/// Keeps an accepted ClamD scan in flight until the test explicitly releases it.
fn fake_clamd_wait_for_release(
    path: &std::path::Path,
    accepted: mpsc::Sender<()>,
    release: mpsc::Receiver<()>,
) -> thread::JoinHandle<()> {
    let listener = UnixListener::bind(path).expect("fake ClamD binds");
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("broker connects");
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("read timeout");
        let mut command = Vec::new();
        loop {
            let mut byte = [0_u8; 1];
            stream.read_exact(&mut byte).expect("command");
            if byte[0] == 0 {
                break;
            }
            command.push(byte[0]);
        }
        assert_eq!(command, b"zINSTREAM");
        loop {
            let mut length = [0_u8; 4];
            stream.read_exact(&mut length).expect("chunk length");
            let length = u32::from_be_bytes(length) as usize;
            if length == 0 {
                break;
            }
            let mut chunk = vec![0_u8; length];
            stream.read_exact(&mut chunk).expect("chunk data");
        }
        accepted.send(()).expect("notify accepted scan");
        release
            .recv_timeout(Duration::from_secs(5))
            .expect("test releases ClamD response");
        let _ = stream.write_all(b"stream: OK\0");
    })
}

#[test]
fn drain_timeout_keeps_admission_closed_until_active_scan_finishes() {
    let clamd_path = unique_path("drain-timeout-clamd.sock");
    let broker_path = unique_path("drain-timeout-broker.sock");
    let (accepted_tx, accepted_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let clamd_worker = fake_clamd_wait_for_release(&clamd_path, accepted_tx, release_rx);
    // SAFETY: geteuid has no preconditions and does not dereference pointers.
    let current_uid = unsafe { nix::libc::geteuid() };
    let (registry, coordinator, server) = start_broker(&clamd_path, &broker_path, current_uid);
    let (shutdown, broker_worker) = serve(server);
    let (object_path, object) = test_object();
    let client_path = broker_path.clone();

    let scan_worker = thread::spawn(move || {
        ShieldIpcClient::with_socket_path(&client_path)
            .scan_open_file(object.as_fd(), ScanTrigger::ExplicitUserRequest)
            .expect("scan completes after ClamD resumes")
    });

    accepted_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("ClamD received complete scan request");

    assert!(
        !coordinator.pause_and_drain(Duration::from_millis(20)),
        "drain must time out while a scan is still active"
    );
    assert!(
        !coordinator.is_accepting(),
        "a drain timeout must leave admission closed"
    );
    assert!(
        !coordinator.resume_admission(),
        "admission cannot reopen while the previous scan is outstanding"
    );

    release_tx.send(()).expect("release fake ClamD");
    assert_eq!(
        scan_worker.join().expect("scan client thread"),
        ShieldScanOutcome::Clean
    );
    assert!(coordinator.pause_and_drain(Duration::from_secs(2)));
    assert_eq!(registry.len().expect("registry drained"), 0);
    assert!(coordinator.resume_admission());
    assert!(coordinator.is_accepting());

    shutdown.store(true, Ordering::Release);
    broker_worker.join().expect("broker thread");
    clamd_worker.join().expect("fake ClamD thread");
    std::fs::remove_file(object_path).expect("remove sample");
    std::fs::remove_file(clamd_path).expect("remove ClamD socket");
}

#[test]
fn eight_concurrent_clients_drain_through_four_workers_without_losing_handles() {
    const SCAN_COUNT: usize = 8;
    let clamd_path = unique_path("concurrent-clamd.sock");
    let broker_path = unique_path("concurrent-broker.sock");
    let clamd_worker = fake_clamd_repeated(&clamd_path, SCAN_COUNT);
    // SAFETY: geteuid has no preconditions and does not dereference pointers.
    let current_uid = unsafe { nix::libc::geteuid() };
    let (registry, coordinator, server) = start_broker(&clamd_path, &broker_path, current_uid);
    let (shutdown, broker_worker) = serve(server);
    let (object_path, object) = test_object();
    drop(object);

    let mut scans = Vec::with_capacity(SCAN_COUNT);
    for _ in 0..SCAN_COUNT {
        let clamd_broker_path = broker_path.clone();
        let scan_object_path = object_path.clone();
        scans.push(thread::spawn(move || {
            let file = OpenOptions::new()
                .read(true)
                .open(scan_object_path)
                .expect("open concurrent scan object");
            ShieldIpcClient::with_socket_path(&clamd_broker_path)
                .scan_open_file(file.as_fd(), ScanTrigger::ExplicitUserRequest)
                .expect("concurrent scan completes")
        }));
    }

    for scan in scans {
        assert_eq!(
            scan.join().expect("concurrent client thread"),
            ShieldScanOutcome::Clean
        );
    }

    assert_eq!(
        registry.len().expect("registry after concurrent scans"),
        0,
        "all per-connection descriptors must be revoked"
    );
    assert!(
        coordinator.pause_and_drain(Duration::from_secs(5)),
        "all accepted scans must drain after concurrent load"
    );
    assert!(coordinator.resume_admission());

    shutdown.store(true, Ordering::Release);
    broker_worker.join().expect("broker thread");
    clamd_worker.join().expect("fake ClamD thread");
    std::fs::remove_file(object_path).expect("remove sample");
    std::fs::remove_file(clamd_path).expect("remove ClamD socket");
}

#[test]
fn ipc_shutdown_interrupts_active_scan_and_reclaims_connection_handles() {
    let clamd_path = unique_path("shutdown-active-clamd.sock");
    let broker_path = unique_path("shutdown-active-broker.sock");
    let (accepted_tx, accepted_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let clamd_worker = fake_clamd_wait_for_release(&clamd_path, accepted_tx, release_rx);
    // SAFETY: geteuid has no preconditions and does not dereference pointers.
    let current_uid = unsafe { nix::libc::geteuid() };
    let (registry, coordinator, server) = start_broker(&clamd_path, &broker_path, current_uid);
    let (shutdown, broker_worker) = serve(server);
    let (object_path, object) = test_object();
    let client_path = broker_path.clone();

    let scan_worker = thread::spawn(move || {
        ShieldIpcClient::with_socket_path(&client_path)
            .scan_open_file(object.as_fd(), ScanTrigger::ExplicitUserRequest)
    });

    accepted_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("ClamD received the active scan");

    shutdown.store(true, Ordering::Release);
    broker_worker
        .join()
        .expect("IPC server shuts down after interrupting active connections");
    release_tx.send(()).expect("release fake ClamD worker");

    assert!(
        scan_worker.join().expect("scan client thread").is_err(),
        "a connection interrupted by service shutdown must not return a clean verdict"
    );
    clamd_worker.join().expect("fake ClamD thread");
    assert!(
        coordinator.pause_and_drain(Duration::from_secs(2)),
        "shutdown must leave no active coordinator jobs"
    );
    assert_eq!(
        registry.len().expect("registry after IPC shutdown"),
        0,
        "all descriptors owned by interrupted sessions must be revoked"
    );

    std::fs::remove_file(object_path).expect("remove sample");
    std::fs::remove_file(clamd_path).expect("remove ClamD socket");
}

#[test]
fn broker_restarts_repeatedly_without_stale_socket_or_descriptor_state() {
    const RESTARTS: usize = 3;
    let clamd_path = unique_path("restart-clamd.sock");
    let clamd_worker = fake_clamd_repeated(&clamd_path, RESTARTS);
    let (object_path, object) = test_object();

    for cycle in 0..RESTARTS {
        let broker_path = unique_path(&format!("restart-{cycle}-broker.sock"));
        // SAFETY: geteuid has no preconditions and does not dereference pointers.
        let current_uid = unsafe { nix::libc::geteuid() };
        let (registry, coordinator, server) = start_broker(&clamd_path, &broker_path, current_uid);
        let (shutdown, broker_worker) = serve(server);

        assert_eq!(
            ShieldIpcClient::with_socket_path(&broker_path)
                .scan_open_file(object.as_fd(), ScanTrigger::ExplicitUserRequest)
                .expect("scan succeeds after broker start"),
            ShieldScanOutcome::Clean,
            "broker restart cycle {cycle} must serve a fresh client"
        );
        assert_eq!(
            registry.len().expect("registry after restart scan"),
            0,
            "cycle {cycle} must release every registered descriptor"
        );
        assert!(coordinator.pause_and_drain(Duration::from_secs(2)));
        shutdown.store(true, Ordering::Release);
        broker_worker
            .join()
            .expect("broker exits cleanly after restart cycle");
        assert!(
            !broker_path.exists(),
            "cycle {cycle} must remove its Unix socket on shutdown"
        );
        assert_eq!(
            registry.len().expect("registry after broker shutdown"),
            0,
            "cycle {cycle} must not retain descriptor state"
        );
    }

    drop(object);
    clamd_worker
        .join()
        .expect("fake ClamD serves every restart");
    std::fs::remove_file(object_path).expect("remove sample");
    std::fs::remove_file(clamd_path).expect("remove ClamD socket");
}
