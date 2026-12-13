// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shield scan coordinator
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded worker pool and authorization boundary for Shield scan requests.
//!
//! The queue is bounded independently from the worker count. Scheduling uses
//! broker-derived work classes and round-robin fairness between peer processes.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    io,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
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

/// Trusted sink for normalized scan verdict events.
pub trait ScanEventRecorder: Send + Sync {
    /// Persists a completed scan result when it represents a security finding.
    fn record_scan_result(&self, result: &ScanResult) -> io::Result<()>;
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
    response: std::sync::mpsc::SyncSender<Result<ScanResult, ScanExecutionError>>,
}

const PRIORITY_CYCLE: [usize; 6] = [0, 0, 0, 1, 1, 2];

struct SchedulerState {
    queues: [HashMap<ProcessKey, VecDeque<ScanJob>>; 3],
    rotation: [VecDeque<ProcessKey>; 3],
    queued: usize,
    capacity: usize,
    cursor: usize,
    stopped: bool,
}

struct ScanScheduler {
    state: Mutex<SchedulerState>,
    ready: Condvar,
}

impl ScanScheduler {
    fn new(capacity: usize) -> Self {
        Self {
            state: Mutex::new(SchedulerState {
                queues: std::array::from_fn(|_| HashMap::new()),
                rotation: std::array::from_fn(|_| VecDeque::new()),
                queued: 0,
                capacity,
                cursor: 0,
                stopped: false,
            }),
            ready: Condvar::new(),
        }
    }

    fn enqueue(&self, job: ScanJob) -> Result<(), Box<ScanJob>> {
        let class = priority_index(job.request.work_class());
        let key = (job.peer.pid(), job.peer.uid(), job.peer.gid());
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.stopped || state.queued >= state.capacity {
            return Err(Box::new(job));
        }
        let needs_rotation = state.queues[class].get(&key).is_none_or(VecDeque::is_empty);
        if needs_rotation {
            state.rotation[class].push_back(key);
        }
        state.queues[class].entry(key).or_default().push_back(job);
        state.queued += 1;
        drop(state);
        self.ready.notify_one();
        Ok(())
    }

    fn dequeue(&self) -> Option<ScanJob> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        loop {
            for _ in 0..PRIORITY_CYCLE.len() {
                let class = PRIORITY_CYCLE[state.cursor];
                state.cursor = (state.cursor + 1) % PRIORITY_CYCLE.len();
                let Some(key) = state.rotation[class].pop_front() else {
                    continue;
                };
                let (job, remove_key) = match state.queues[class].get_mut(&key) {
                    Some(queue) => {
                        let job = queue.pop_front();
                        (job, queue.is_empty())
                    }
                    None => (None, false),
                };
                if remove_key {
                    state.queues[class].remove(&key);
                } else if job.is_some() {
                    state.rotation[class].push_back(key);
                }
                if job.is_some() {
                    state.queued = state.queued.saturating_sub(1);
                    return job;
                }
            }
            if state.stopped && state.queued == 0 {
                return None;
            }
            state = self
                .ready
                .wait(state)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }

    fn stop(&self) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.stopped = true;
        drop(state);
        self.ready.notify_all();
    }
}

fn priority_index(class: aurea_desktop_api::security::ScanWorkClass) -> usize {
    use aurea_desktop_api::security::ScanWorkClass;
    match class {
        ScanWorkClass::PreExecution => 0,
        ScanWorkClass::OnDemand => 1,
        ScanWorkClass::BackgroundRevalidation => 2,
    }
}

/// A cancellable handle to one queued or active scan.
pub struct ScanTicket {
    response: std::sync::mpsc::Receiver<Result<ScanResult, ScanExecutionError>>,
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
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(ScanExecutionError::WorkerStopped);
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    if !peer_connected() {
                        self.cancel();
                    }
                }
            }
        }
    }

    pub fn try_result(
        &self,
    ) -> Result<Option<Result<ScanResult, ScanExecutionError>>, std::sync::mpsc::RecvError> {
        match self.response.try_recv() {
            Ok(result) => Ok(Some(result)),
            Err(std::sync::mpsc::TryRecvError::Empty) => Ok(None),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Err(std::sync::mpsc::RecvError),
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
    scheduler: Arc<ScanScheduler>,
    workers: Vec<JoinHandle<()>>,
    authorizer: Arc<dyn ScanAuthorizer>,
    admission: AdmissionGate,
    audit_recorder_configured: bool,
    audit_recording_healthy: Arc<AtomicBool>,
}

impl ScanCoordinator {
    pub fn new(
        config: ScanCoordinatorConfig,
        client: Arc<ClamdClient>,
        resolver: Arc<dyn ScanObjectResolver>,
        authorizer: Arc<dyn ScanAuthorizer>,
    ) -> io::Result<Self> {
        Self::new_inner(config, client, resolver, authorizer, None)
    }

    /// Creates a coordinator that records confirmed findings before returning
    /// the scan result to its caller.
    pub fn new_with_event_recorder(
        config: ScanCoordinatorConfig,
        client: Arc<ClamdClient>,
        resolver: Arc<dyn ScanObjectResolver>,
        authorizer: Arc<dyn ScanAuthorizer>,
        recorder: Arc<dyn ScanEventRecorder>,
    ) -> io::Result<Self> {
        Self::new_inner(config, client, resolver, authorizer, Some(recorder))
    }

    fn new_inner(
        config: ScanCoordinatorConfig,
        client: Arc<ClamdClient>,
        resolver: Arc<dyn ScanObjectResolver>,
        authorizer: Arc<dyn ScanAuthorizer>,
        recorder: Option<Arc<dyn ScanEventRecorder>>,
    ) -> io::Result<Self> {
        let scheduler = Arc::new(ScanScheduler::new(config.queue_capacity));
        let audit_recording_healthy = Arc::new(AtomicBool::new(true));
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
            let worker_scheduler = Arc::clone(&scheduler);
            let client = Arc::clone(&client);
            let resolver = Arc::clone(&resolver);
            let worker_admission = Arc::clone(&admission);
            let worker_recorder = recorder.clone();
            let worker_audit_health = Arc::clone(&audit_recording_healthy);
            let worker = match thread::Builder::new()
                .name(format!("aurea-shield-scan-{index}"))
                .spawn(move || {
                    worker_loop(
                        worker_scheduler,
                        client,
                        resolver,
                        worker_admission,
                        worker_recorder,
                        worker_audit_health,
                    )
                }) {
                Ok(worker) => worker,
                Err(error) => {
                    scheduler.stop();
                    return Err(error);
                }
            };
            workers.push(worker);
        }

        Ok(Self {
            scheduler,
            workers,
            authorizer,
            admission,
            audit_recorder_configured: recorder.is_some(),
            audit_recording_healthy,
        })
    }

    /// Returns None when no event recorder was configured. Once a durable
    /// finding write fails, health remains false until the coordinator is
    /// restarted with a healthy journal.
    pub fn audit_recording_healthy(&self) -> Option<bool> {
        self.audit_recorder_configured
            .then(|| self.audit_recording_healthy.load(Ordering::Acquire))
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

        let (response, receiver) = std::sync::mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let job = ScanJob {
            request,
            peer,
            cancelled: Arc::clone(&cancelled),
            response,
        };

        // Hold the admission lock through enqueue so pause_and_drain cannot
        // observe zero outstanding work between admission and queue insertion.
        let (lock, _) = &*self.admission;
        let mut state = lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !state.accepting {
            return Err(ScanSubmissionError::CoordinatorStopped);
        }
        let process_key = process_key(peer);
        reserve_admission_slot(&mut state, process_key)?;
        let result = match self.scheduler.enqueue(job) {
            Ok(()) => Ok(ScanTicket {
                response: receiver,
                cancelled,
            }),
            Err(_) => {
                release_admission_slot(&mut state, process_key);
                Err(ScanSubmissionError::QueueFull)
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

fn process_key(peer: ScanPeerIdentity) -> ProcessKey {
    (peer.pid(), peer.uid(), peer.gid())
}

fn reserve_admission_slot(
    state: &mut AdmissionState,
    key: ProcessKey,
) -> Result<(), ScanSubmissionError> {
    let process_outstanding = state.process_outstanding.get(&key).copied().unwrap_or(0);
    if process_outstanding >= MAX_OUTSTANDING_PER_PROCESS {
        return Err(ScanSubmissionError::ProcessQuotaExceeded);
    }

    state.outstanding += 1;
    state
        .process_outstanding
        .insert(key, process_outstanding + 1);
    Ok(())
}

fn release_admission_slot(state: &mut AdmissionState, key: ProcessKey) {
    state.outstanding = state.outstanding.saturating_sub(1);
    decrement_process_count(&mut state.process_outstanding, key);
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
    scheduler: Arc<ScanScheduler>,
    client: Arc<ClamdClient>,
    resolver: Arc<dyn ScanObjectResolver>,
    admission: AdmissionGate,
    recorder: Option<Arc<dyn ScanEventRecorder>>,
    audit_recording_healthy: Arc<AtomicBool>,
) {
    loop {
        let Some(job) = scheduler.dequeue() else {
            return;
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

        if let (Some(recorder), Ok(scan_result)) = (&recorder, &result)
            && matches!(scan_result.verdict(), ScanVerdict::ThreatDetected { .. })
            && recorder.record_scan_result(scan_result).is_err()
        {
            audit_recording_healthy.store(false, Ordering::Release);
        }

        // Preserve the actual scanner verdict even if audit persistence fails.
        // The service must check audit_recording_healthy() before treating a
        // pre-execution scan as sufficient authorization to execute.
        let _ = job.response.send(result);
        let (lock, changed) = &*admission;
        let mut state = lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        release_admission_slot(&mut state, process_key(job.peer));
        if state.outstanding == 0 {
            changed.notify_all();
        }
    }
}

impl Drop for ScanCoordinator {
    fn drop(&mut self) {
        // Stop admission to the scheduler and let workers drain accepted jobs.
        // Worker handles are detached here; service shutdown must drain scans first.
        self.scheduler.stop();
        self.workers.clear();
    }
}

#[cfg(test)]
mod scheduler_tests {
    use super::*;
    use aurea_desktop_api::security::{
        ScanObjectHandle, ScanRequestId, ScanResourceBudget, ScanTrigger, ScanWorkClass,
    };
    use std::os::unix::net::UnixStream;

    fn peer() -> ScanPeerIdentity {
        let (stream, _other) = UnixStream::pair().expect("create peer socket");
        ScanPeerIdentity::from_unix_stream(&stream).expect("read peer credentials")
    }

    fn request(id: u8) -> ScanRequest {
        let mut request_id = [0_u8; 16];
        request_id[0] = id;
        let mut object_id = [0_u8; 16];
        object_id[0] = id;
        ScanRequest::new(
            ScanRequestId::new(request_id).expect("valid request id"),
            ScanObjectHandle::new(object_id).expect("valid object handle"),
            ScanTrigger::ExplicitUserRequest,
            ScanWorkClass::OnDemand,
            ScanResourceBudget::new(1_000, 2_000, 1024, 1024, 1024, 1, 1)
                .expect("valid scan budget"),
        )
    }

    fn job(id: u8, peer: ScanPeerIdentity) -> ScanJob {
        let (response, _receiver) = std::sync::mpsc::sync_channel(1);
        ScanJob {
            request: request(id),
            peer,
            cancelled: Arc::new(AtomicBool::new(false)),
            response,
        }
    }

    fn admission_state() -> AdmissionState {
        AdmissionState {
            accepting: true,
            outstanding: 0,
            process_outstanding: HashMap::new(),
        }
    }

    struct RejectingResolver;

    impl ScanObjectResolver for RejectingResolver {
        fn resolve_readonly(
            &self,
            _object: ScanObjectHandle,
            _peer: ScanPeerIdentity,
        ) -> io::Result<std::os::fd::OwnedFd> {
            Err(io::Error::other(
                "cancelled queued job must never resolve its object",
            ))
        }
    }

    #[test]
    fn cancellation_storm_drains_512_queued_jobs_without_touching_objects() {
        const JOBS: usize = 512;
        let scheduler = Arc::new(ScanScheduler::new(JOBS));
        let peer = ScanPeerIdentity { pid: 7001, uid: 1000, gid: 1000 };
        let process = process_key(peer);
        let admission = Arc::new((
            Mutex::new(AdmissionState {
                accepting: false,
                outstanding: JOBS,
                process_outstanding: HashMap::from([(process, JOBS)]),
            }),
            Condvar::new(),
        ));
        let mut receivers = Vec::with_capacity(JOBS);

        for index in 0..JOBS {
            let (response, receiver) = std::sync::mpsc::sync_channel(1);
            let mut request_id = [0_u8; 16];
            request_id[..8].copy_from_slice(&(index as u64 + 1).to_le_bytes());
            let mut object_id = [0_u8; 16];
            object_id[..8].copy_from_slice(&(index as u64 + 1).to_le_bytes());
            let request = ScanRequest::new(
                ScanRequestId::new(request_id).expect("valid request id"),
                ScanObjectHandle::new(object_id).expect("valid object handle"),
                ScanTrigger::ExplicitUserRequest,
                ScanWorkClass::OnDemand,
                ScanResourceBudget::new(1_000, 2_000, 1024, 1024, 1024, 1, 1)
                    .expect("valid scan budget"),
            );
            let cancelled = Arc::new(AtomicBool::new(true));
            let job = ScanJob {
                request,
                peer,
                cancelled,
                response,
            };
            assert!(scheduler.enqueue(job).is_ok(), "job fits bounded queue");
            receivers.push(receiver);
        }

        scheduler.stop();
        let worker_scheduler = Arc::clone(&scheduler);
        let worker_admission = Arc::clone(&admission);
        let worker = thread::spawn(move || {
            worker_loop(
                worker_scheduler,
                Arc::new(ClamdClient::with_socket_path(
                    "/nonexistent/aurea-clamd.sock",
                )),
                Arc::new(RejectingResolver),
                worker_admission,
                None,
                Arc::new(AtomicBool::new(true)),
            );
        });

        for receiver in receivers {
            let result = receiver
                .recv_timeout(Duration::from_secs(5))
                .expect("cancelled queued scan must complete promptly")
                .expect("cancellation is a verdict, not an engine failure");
            assert!(matches!(
                result.verdict(),
                ScanVerdict::Incomplete {
                    reason: ScanIncompleteReason::Cancelled
                }
            ));
        }

        worker
            .join()
            .expect("worker exits after draining cancelled jobs");
        let (lock, _) = &*admission;
        let state = lock.lock().expect("admission state lock");
        assert_eq!(state.outstanding, 0);
        assert!(state.process_outstanding.is_empty());
    }

    #[test]
    fn process_quota_rejects_the_ninth_outstanding_request() {
        let mut state = admission_state();
        let key = (2001, 1000, 1000);

        for _ in 0..MAX_OUTSTANDING_PER_PROCESS {
            reserve_admission_slot(&mut state, key).expect("quota slot available");
        }
        assert_eq!(state.outstanding, MAX_OUTSTANDING_PER_PROCESS);
        assert_eq!(
            state.process_outstanding.get(&key),
            Some(&MAX_OUTSTANDING_PER_PROCESS)
        );

        assert!(matches!(
            reserve_admission_slot(&mut state, key),
            Err(ScanSubmissionError::ProcessQuotaExceeded)
        ));
        assert_eq!(state.outstanding, MAX_OUTSTANDING_PER_PROCESS);
        assert_eq!(
            state.process_outstanding.get(&key),
            Some(&MAX_OUTSTANDING_PER_PROCESS)
        );
    }

    #[test]
    fn concurrent_admission_race_never_grants_more_than_the_process_quota() {
        use std::sync::Barrier;

        const CONTENDERS: usize = 64;
        let state = Arc::new(Mutex::new(admission_state()));
        let barrier = Arc::new(Barrier::new(CONTENDERS));
        let key = (2501, 1000, 1000);
        let mut contenders = Vec::with_capacity(CONTENDERS);

        for _ in 0..CONTENDERS {
            let state = Arc::clone(&state);
            let barrier = Arc::clone(&barrier);
            contenders.push(thread::spawn(move || {
                barrier.wait();
                let mut state = state.lock().expect("admission state lock");
                reserve_admission_slot(&mut state, key).is_ok()
            }));
        }

        let admitted = contenders
            .into_iter()
            .map(|contender| contender.join().expect("contender thread"))
            .filter(|was_admitted| *was_admitted)
            .count();
        let mut state = state.lock().expect("admission state lock");

        assert_eq!(admitted, MAX_OUTSTANDING_PER_PROCESS);
        assert_eq!(state.outstanding, MAX_OUTSTANDING_PER_PROCESS);
        assert_eq!(
            state.process_outstanding.get(&key),
            Some(&MAX_OUTSTANDING_PER_PROCESS)
        );

        for _ in 0..admitted {
            release_admission_slot(&mut state, key);
        }
        assert_eq!(state.outstanding, 0);
        assert!(state.process_outstanding.is_empty());
    }

    #[test]
    fn process_quotas_are_isolated_between_authenticated_processes() {
        let mut state = admission_state();
        let process_a = (3001, 1000, 1000);
        let process_b = (3002, 1000, 1000);

        for _ in 0..MAX_OUTSTANDING_PER_PROCESS {
            reserve_admission_slot(&mut state, process_a).expect("A fills only its own quota");
        }
        reserve_admission_slot(&mut state, process_b).expect("B retains an independent quota");

        assert_eq!(state.outstanding, MAX_OUTSTANDING_PER_PROCESS + 1);
        assert_eq!(
            state.process_outstanding.get(&process_a),
            Some(&MAX_OUTSTANDING_PER_PROCESS)
        );
        assert_eq!(state.process_outstanding.get(&process_b), Some(&1));
    }

    #[test]
    fn releasing_a_completed_or_cancelled_job_restores_its_process_quota() {
        let mut state = admission_state();
        let key = (4001, 1000, 1000);

        for _ in 0..MAX_OUTSTANDING_PER_PROCESS {
            reserve_admission_slot(&mut state, key).expect("quota slot available");
        }
        release_admission_slot(&mut state, key);
        reserve_admission_slot(&mut state, key).expect("released slot can be reused");

        assert_eq!(state.outstanding, MAX_OUTSTANDING_PER_PROCESS);
        assert_eq!(
            state.process_outstanding.get(&key),
            Some(&MAX_OUTSTANDING_PER_PROCESS)
        );
    }

    #[test]
    fn rejected_scheduler_enqueue_rolls_back_global_and_process_admission() {
        let mut state = admission_state();
        let key = (5001, 1000, 1000);
        let scheduler = ScanScheduler::new(1);
        scheduler.stop();

        reserve_admission_slot(&mut state, key).expect("reserve before enqueue");
        let enqueue_result =
            scheduler.enqueue(job(9, ScanPeerIdentity { pid: key.0, uid: key.1, gid: key.2 }));
        assert!(enqueue_result.is_err(), "stopped scheduler rejects enqueue");
        release_admission_slot(&mut state, key);

        assert_eq!(state.outstanding, 0);
        assert!(state.process_outstanding.is_empty());
    }

    #[test]
    fn admission_accounting_survives_one_hundred_thousand_reserve_release_cycles() {
        let mut state = admission_state();
        let process_a = (6001, 1000, 1000);
        let process_b = (6002, 1000, 1000);

        for cycle in 0..100_000 {
            let key = if cycle % 2 == 0 { process_a } else { process_b };
            reserve_admission_slot(&mut state, key).expect("single slot stays within quota");
            release_admission_slot(&mut state, key);
            assert_eq!(
                state.outstanding, 0,
                "no global admission debt at cycle {cycle}"
            );
            assert!(
                state.process_outstanding.is_empty(),
                "no per-process debt at cycle {cycle}"
            );
        }
    }

    #[test]
    fn scheduler_never_exceeds_its_pending_queue_capacity() {
        let scheduler = ScanScheduler::new(1);
        let peer = peer();

        assert!(scheduler.enqueue(job(1, peer)).is_ok(), "first job fits");
        let rejected = scheduler
            .enqueue(job(2, peer))
            .expect_err("second pending job exceeds capacity");

        assert_eq!(
            rejected.request.request_id().as_bytes()[0],
            2,
            "rejected job must be returned to its caller"
        );
        let dequeued = scheduler.dequeue().expect("first job remains queued");
        assert_eq!(dequeued.request.request_id().as_bytes()[0], 1);
        scheduler.stop();
        assert!(scheduler.dequeue().is_none());
    }

    #[test]
    fn scheduler_drains_accepted_jobs_after_stop_and_then_exits() {
        let scheduler = ScanScheduler::new(2);
        let peer = peer();
        assert!(scheduler.enqueue(job(7, peer)).is_ok(), "job accepted");
        scheduler.stop();

        let accepted = scheduler.dequeue().expect("accepted job must drain");
        assert_eq!(accepted.request.request_id().as_bytes()[0], 7);
        assert!(
            scheduler.dequeue().is_none(),
            "stopped scheduler exits only after accepted jobs are drained"
        );
    }

    #[test]
    fn scheduler_rotates_between_processes_instead_of_draining_one_queue() {
        let scheduler = ScanScheduler::new(4);
        let process_a = ScanPeerIdentity { pid: 1001, uid: 1000, gid: 1000 };
        let process_b = ScanPeerIdentity { pid: 1002, uid: 1000, gid: 1000 };

        assert!(scheduler.enqueue(job(1, process_a)).is_ok());
        assert!(scheduler.enqueue(job(2, process_a)).is_ok());
        assert!(scheduler.enqueue(job(3, process_b)).is_ok());

        let first = scheduler.dequeue().expect("first process A job");
        let second = scheduler.dequeue().expect("process B gets a turn");
        let third = scheduler.dequeue().expect("remaining process A job");

        assert_eq!(first.request.request_id().as_bytes()[0], 1);
        assert_eq!(
            second.request.request_id().as_bytes()[0],
            3,
            "a second process must receive service before A drains its backlog"
        );
        assert_eq!(third.request.request_id().as_bytes()[0], 2);

        scheduler.stop();
        assert!(scheduler.dequeue().is_none());
    }

    #[test]
    fn scheduler_does_not_accept_new_jobs_after_stop() {
        let scheduler = ScanScheduler::new(1);
        let peer = peer();
        scheduler.stop();

        assert!(
            scheduler.enqueue(job(9, peer)).is_err(),
            "stopped scheduler must reject new work"
        );
    }
}

#[cfg(test)]
#[path = "../../tests/unit/clamd_coordinator.rs"]
mod scheduler_tests;
