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
        let peer = super::super::client::test_support::for_test(7001, 1000, 1000);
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
            scheduler.enqueue(job(9, super::super::client::test_support::for_test(key.0, key.1, key.2)));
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
        let process_a = super::super::client::test_support::for_test(1001, 1000, 1000);
        let process_b = super::super::client::test_support::for_test(1002, 1000, 1000);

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
