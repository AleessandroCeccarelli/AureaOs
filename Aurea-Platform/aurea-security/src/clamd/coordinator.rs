// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield scan coordinator
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded worker pool and authorization boundary for Shield scan requests.
//!
//! The queue is bounded independently from the worker count. No application
//! controls worker creation, queue capacity or ClamD command selection.

use std::{
    collections::{HashMap, HashSet},
    io,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvError, RecvTimeoutError, SyncSender, TrySendError},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use aurea_desktop_api::security::{ScanIncompleteReason, ScanRequest, ScanResult, ScanVerdict};

use super::client::{ClamdClient, ClamdClientError, ScanObjectResolver, ScanPeerIdentity};

/// Maximum queued plus active scan requests owned by one authenticated process.
const MAX_OUTSTANDING_PER_PROCESS: usize = 8;
type ProcessKey = (i32, u32, u32);

/// Authorization policy evaluated before a request can enter the queue.
pub trait ScanAuthorizer: Send + Sync {
    /// Authorizes a peer before it may register descriptors or allocate handles.
    fn authorize_peer(&self, peer: ScanPeerIdentity) -> io::Result<()>;

    /// Applies request-specific policy after the peer-level admission check.
    fn authorize(&self, peer: ScanPeerIdentity, request: &ScanRequest) -> io::Result<()>;
}

/// Minimal UID allow-list policy for trusted service identities.
///
/// Production policy can replace this with AureaOS capability and consent checks.
pub struct ScanUidAllowList {
    allowed_uids: HashSet<u32>,
}

impl ScanUidAllowList {
    pub fn new(allowed_uids: impl IntoIterator<Item = u32>) -> Self {
        Self {
            allowed_uids: allowed_uids.into_iter().collect(),
        }
    }
}

impl ScanAuthorizer for ScanUidAllowList {
    fn authorize_peer(&self, peer: ScanPeerIdentity) -> io::Result<()> {
        if self.allowed_uids.contains(&peer.uid()) {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "peer UID is not authorized to request scans",
            ))
        }
    }

    fn authorize(&self, peer: ScanPeerIdentity, _request: &ScanRequest) -> io::Result<()> {
        self.authorize_peer(peer)
    }
}

/// Fixed global concurrency and bounded pending-work capacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanCoordinatorConfig {
    worker_count: usize,
    queue_capacity: usize,
}

impl ScanCoordinatorConfig {
    pub fn new(
        worker_count: usize,
        queue_capacity: usize,
    ) -> Result<Self, ScanCoordinatorConfigError> {
        if worker_count == 0 || queue_capacity == 0 {
            return Err(ScanCoordinatorConfigError::ZeroCapacity);
        }
        if worker_count > 32 || queue_capacity > 4096 {
            return Err(ScanCoordinatorConfigError::CapacityTooLarge);
        }
        Ok(Self {
            worker_count,
            queue_capacity,
        })
    }

    pub const fn worker_count(self) -> usize {
        self.worker_count
    }
    pub const fn queue_capacity(self) -> usize {
        self.queue_capacity
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanCoordinatorConfigError {
    ZeroCapacity,
    CapacityTooLarge,
}

#[derive(Debug)]
pub enum ScanSubmissionError {
    Unauthorized(io::Error),
    QueueFull,
    CoordinatorStopped,
    ProcessQuotaExceeded,
}

#[derive(Debug)]
pub enum ScanExecutionError {
    Engine(ClamdClientError),
    WorkerStopped,
}

struct ScanJob {
    request: ScanRequest,
    peer: ScanPeerIdentity,
    cancelled: Arc<AtomicBool>,
    response: SyncSender<Result<ScanResult, ScanExecutionError>>,
}

/// A cancellable handle to one queued or active scan.
pub struct ScanTicket {
    response: Receiver<Result<ScanResult, ScanExecutionError>>,
    cancelled: Arc<AtomicBool>,
}

impl ScanTicket {
    /// Requests cancellation. Active scans observe this between bounded socket reads.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    pub fn wait(self) -> Result<ScanResult, ScanExecutionError> {
        self.response
            .recv()
            .unwrap_or(Err(ScanExecutionError::WorkerStopped))
    }

    /// Waits for completion while periodically checking the owning transport.
    /// A disconnected peer cancels queued or active work; the method still
    /// waits for the worker to observe cancellation before returning.
    pub fn wait_with_cancellation_check(
        self,
        mut peer_connected: impl FnMut() -> bool,
    ) -> Result<ScanResult, ScanExecutionError> {
        loop {
            match self.response.recv_timeout(Duration::from_millis(100)) {
                Ok(result) => return result,
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(ScanExecutionError::WorkerStopped);
                }
                Err(RecvTimeoutError::Timeout) => {
                    if !peer_connected() {
                        self.cancel();
                    }
                }
            }
        }
    }

    pub fn try_result(&self) -> Result<Option<Result<ScanResult, ScanExecutionError>>, RecvError> {
        match self.response.try_recv() {
            Ok(result) => Ok(Some(result)),
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            Err(mpsc::TryRecvError::Disconnected) => Err(RecvError),
        }
    }
}

impl Drop for ScanTicket {
    fn drop(&mut self) {
        // Abandoning a ticket is an explicit cancellation request.
        self.cancelled.store(true, Ordering::Release);
    }
}

#[derive(Debug)]
struct AdmissionState {
    accepting: bool,
    outstanding: usize,
    process_outstanding: HashMap<ProcessKey, usize>,
}

type AdmissionGate = Arc<(Mutex<AdmissionState>, Condvar)>;

/// Process-local bounded coordinator. Constructed only by the trusted Shield service.
pub struct ScanCoordinator {
    sender: SyncSender<ScanJob>,
    workers: Vec<JoinHandle<()>>,
    authorizer: Arc<dyn ScanAuthorizer>,
    admission: AdmissionGate,
}

impl ScanCoordinator {
    pub fn new(
        config: ScanCoordinatorConfig,
        client: Arc<ClamdClient>,
        resolver: Arc<dyn ScanObjectResolver>,
        authorizer: Arc<dyn ScanAuthorizer>,
    ) -> io::Result<Self> {
        let (sender, receiver) = mpsc::sync_channel::<ScanJob>(config.queue_capacity);
        let receiver = Arc::new(Mutex::new(receiver));
        let mut workers = Vec::with_capacity(config.worker_count);
        let admission = Arc::new((
            Mutex::new(AdmissionState {
                accepting: false,
                outstanding: 0,
                process_outstanding: HashMap::new(),
            }),
            Condvar::new(),
        ));

        for index in 0..config.worker_count {
            let receiver = Arc::clone(&receiver);
            let client = Arc::clone(&client);
            let resolver = Arc::clone(&resolver);
            let worker_admission = Arc::clone(&admission);
            let worker = thread::Builder::new()
                .name(format!("aurea-shield-scan-{index}"))
                .spawn(move || worker_loop(receiver, client, resolver, worker_admission))?;
            workers.push(worker);
        }

        Ok(Self {
            sender,
            workers,
            authorizer,
            admission,
        })
    }

    /// Rejects untrusted peers before they can register file descriptors.
    pub fn authorize_peer(&self, peer: ScanPeerIdentity) -> io::Result<()> {
        self.authorizer.authorize_peer(peer)
    }

    /// Authorizes synchronously, then queues the request without blocking.
    pub fn submit(
        &self,
        peer: ScanPeerIdentity,
        request: ScanRequest,
    ) -> Result<ScanTicket, ScanSubmissionError> {
        self.authorizer
            .authorize(peer, &request)
            .map_err(ScanSubmissionError::Unauthorized)?;

        let (response, receiver) = mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let job = ScanJob {
            request,
            peer,
            cancelled: Arc::clone(&cancelled),
            response,
        };

        // Hold the admission lock through try_send so pause_and_drain cannot
        // observe zero outstanding work between admission and queue insertion.
        let (lock, _) = &*self.admission;
        let mut state = lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !state.accepting {
            return Err(ScanSubmissionError::CoordinatorStopped);
        }
        let process_key = (peer.pid(), peer.uid(), peer.gid());
        let process_outstanding = state
            .process_outstanding
            .get(&process_key)
            .copied()
            .unwrap_or(0);
        if process_outstanding >= MAX_OUTSTANDING_PER_PROCESS {
            return Err(ScanSubmissionError::ProcessQuotaExceeded);
        }
        state.outstanding += 1;
        state
            .process_outstanding
            .insert(process_key, process_outstanding + 1);
        let result = match self.sender.try_send(job) {
            Ok(()) => Ok(ScanTicket {
                response: receiver,
                cancelled,
            }),
            Err(TrySendError::Full(_)) => {
                state.outstanding -= 1;
                decrement_process_count(&mut state.process_outstanding, process_key);
                Err(ScanSubmissionError::QueueFull)
            }
            Err(TrySendError::Disconnected(_)) => {
                state.outstanding -= 1;
                decrement_process_count(&mut state.process_outstanding, process_key);
                Err(ScanSubmissionError::CoordinatorStopped)
            }
        };
        if state.outstanding == 0 {
            self.admission.1.notify_all();
        }
        result
    }

    /// Rejects new requests and waits until queued and active scans finish.
    /// A timeout leaves admission closed; callers must not stop ClamD while
    /// outstanding requests may still be using its socket.
    pub fn pause_and_drain(&self, timeout: Duration) -> bool {
        let deadline = std::time::Instant::now() + timeout;
        let (lock, changed) = &*self.admission;
        let mut state = lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.accepting = false;
        while state.outstanding != 0 {
            let Some(remaining) = deadline.checked_duration_since(std::time::Instant::now()) else {
                return false;
            };
            let (next, result) = changed
                .wait_timeout(state, remaining)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            state = next;
            if result.timed_out() && state.outstanding != 0 {
                return false;
            }
        }
        true
    }

    /// Reopens request admission only after the scanner runtime is healthy.
    pub fn resume_admission(&self) -> bool {
        let (lock, _) = &*self.admission;
        let mut state = lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.outstanding != 0 {
            return false;
        }
        state.accepting = true;
        true
    }

    pub fn is_accepting(&self) -> bool {
        let (lock, _) = &*self.admission;
        lock.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .accepting
    }
}

fn decrement_process_count(counts: &mut HashMap<ProcessKey, usize>, key: ProcessKey) {
    if let Some(count) = counts.get_mut(&key) {
        *count = count.saturating_sub(1);
        if *count == 0 {
            counts.remove(&key);
        }
    }
}

fn worker_loop(
    receiver: Arc<Mutex<Receiver<ScanJob>>>,
    client: Arc<ClamdClient>,
    resolver: Arc<dyn ScanObjectResolver>,
    admission: AdmissionGate,
) {
    loop {
        let job = {
            let Ok(receiver) = receiver.lock() else {
                return;
            };
            match receiver.recv() {
                Ok(job) => job,
                Err(_) => return,
            }
        };

        let result = if job.cancelled.load(Ordering::Acquire) {
            Ok(ScanResult::new(
                job.request.request_id(),
                ScanVerdict::Incomplete {
                    reason: ScanIncompleteReason::Cancelled,
                },
            ))
        } else {
            client
                .scan_cancellable(&job.request, job.peer, resolver.as_ref(), &job.cancelled)
                .map_err(ScanExecutionError::Engine)
        };

        let _ = job.response.send(result);
        let (lock, changed) = &*admission;
        let mut state = lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.outstanding = state.outstanding.saturating_sub(1);
        decrement_process_count(
            &mut state.process_outstanding,
            (job.peer.pid(), job.peer.uid(), job.peer.gid()),
        );
        if state.outstanding == 0 {
            changed.notify_all();
        }
    }
}

impl Drop for ScanCoordinator {
    fn drop(&mut self) {
        // Dropping the final sender closes the queue; detached workers exit
        // after draining it. Do not join while sender is still alive.
        self.workers.clear();
    }
}
