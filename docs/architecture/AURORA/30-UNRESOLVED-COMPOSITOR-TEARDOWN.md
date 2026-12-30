<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Unresolved compositor teardown — retained ownership contract

**Status:** architecture decision record; Shell lifecycle groundwork partially implemented.  
**Scope:** Desktop worker, Wayland runtime, Display device owner and Aurea Session.  
**Validation:** source inspection only. No build, test, CI, ISO or hardware validation.

## 1. Problem statement

A failed Display teardown must not be followed by destruction of the objects
that still own or authorize its hardware resources.

The current worker entry calls `DisplayDeviceOwner::shutdown`, then drops the
owner regardless of the result, and finally consumes `SessionOwner` through
`close(self)`. This is unsafe when Display still owns scanout, framebuffer,
mode-blob, GBM or descriptor-derived resources.

The failure cannot be repaired by merely skipping `SessionOwner::close`:
`AureaSession::Drop` attempts best-effort closure of remaining open
registrations. Likewise, `DisplayDeviceOwner::Drop` releases its GBM and DRM
owners. Returning from the worker entry therefore destroys the stack-owned
owners even if an error is returned to Shell.

## 2. Source-backed lifecycle constraints

The current source establishes these constraints:

- `WaylandCompositorService::run_until_with_source_teardown` invokes the
  domain teardown hook, then closes the source registry and removes all
  remaining domain sources even when the hook fails.
- `WaylandCompositorService::Drop` repeats source-registry closure as a
  fallback. The runtime cannot be used as a live Calloop retry loop after its
  shutdown method returns.
- Shell's compositor worker wraps the complete entry in `catch_unwind`,
  publishes Shell shutdown after every return or panic, and then lets the
  caller join the worker.
- `CompositorWorkerContext` currently exposes readiness, the start gate and
  a shutdown observation. It has no recovery command channel or retained
  worker-exit protocol.
- `SessionOwner::close(self)` consumes the owner. Its inner
  `AureaSession::Drop` attempts best-effort closure of still-open registrations.
- `DisplayDeviceOwner::Drop` releases GBM before its DRM descriptor duplicate.
  It does not prove scanout disabled, retire framebuffer guards or preserve
  unresolved resources.

These constraints rule out a local early-return fix in `worker_entry.rs`.

## 3. Required ownership invariant

Until Display teardown has positively established that all device-owned
resources are retired:

1. `DisplayDeviceOwner` remains alive and remains the owner of its runtime,
   GBM manager, DRM descriptor duplicate, framebuffer/mode guards and
   Session device token.
2. `SessionOwner` remains alive and remains the owner of the authoritative
   Aurea Session and original libseat registrations.
3. No code path consumes `SessionOwner`, drops `DisplayDeviceOwner`, or
   acknowledges successful device closure.
4. A failed operation retains its exact resource guard or unresolved state.
   An error must not be translated into success or treated as evidence that
   scanout is disabled.
5. No `mem::forget`, unsafe leak, process-global hidden owner, or Drop-based
   substitute is permitted.

The worker thread is the natural ownership boundary because these owners
contain `Rc`/ `RefCell` state and are deliberately owner-thread confined.
They must not be moved into a cross-thread quarantine.

## 4. Lifecycle phases

The composition root must distinguish these phases explicitly:

1. **Dispatching** — Wayland and domain sources are registered and active.
2. **Shutdown requested** — Shell has requested orderly shutdown.
3. **Transport detached** — Display and Session sources have been explicitly
   unregistered; the runtime has removed any remaining source registrations.
4. **Display quiescing** — submissions are stopped and every physically owned
   scanout target is being disabled and retired using confirmed evidence.
5. **Teardown blocked** — at least one operation failed or ownership remains
   unresolved. Display and Session owners remain alive on the worker thread.
6. **Display retired** — all scanout targets are disabled, KMS framebuffer
   registrations and backing guards are retired, mode blobs are destroyed or
   proven absent, output generations are retired, and Display close completes.
7. **Session closing** — only after Display retirement, original Session
   registrations are closed.
8. **Closed** — all owners may be dropped and the worker may return.

A transition from **Teardown blocked** to a terminal state requires a new
explicit recovery attempt and fresh validation. It must not be inferred from
elapsed time, a prior failed attempt, source removal, or Drop.

## 5. Recovery control boundary

The current Shell worker context is insufficient to coordinate a blocked
teardown. A follow-up design must provide an explicit, typed recovery-control
path while preserving thread affinity.

The control contract must allow the owner thread to:
- report a structured blocked-teardown status to Shell without destroying
  Display or Session ownership;
- remain alive after the Wayland source registry has closed;
- receive an explicit retry or abort/recovery decision from the lifecycle
  owner;
- retry only operations whose APIs preserve ownership on failure;
- report terminal success only after Display retirement and Session closure.

The control channel must not transfer `Rc`, `RefCell`, DRM descriptors,
GBM objects, KMS guards, Session tokens or domain managers across threads.
Only typed status and commands may cross the boundary.

The exact Shell-facing API, shutdown UX and policy for a permanently
unrecoverable kernel/device failure remain design work. Do not invent a
retry-count limit or silently spin. A bounded backoff and operator-visible
blocked state may be considered only as part of that explicit policy.

## 6. Display retirement remains a separate prerequisite

This worker contract does not implement scanout teardown. The Display path
must still orchestrate, for every physically owned target:

- stop new presentation submissions and freeze topology mutation;
- establish exact CRTC/connector/plane ownership and reject unsupported
  shared-target ambiguity;
- perform and confirm blocking atomic scanout disable;
- detach KMS lifecycle state only after confirmed disable;
- explicitly destroy every detached framebuffer registration while retaining
  guards on failure;
- retire active mode blobs or validate evidence that no blob was ever owned;
- release GBM backing allocations only after framebuffer destruction;
- retire output registry entries and device generations only after all
  resource owners are resolved;
- complete Display close before returning the Session token.

A per-output disable helper is not a device-wide shutdown coordinator.
Cross-device atomicity is not assumed.

## 7. Implementation sequence

Work in this order; do not combine unrelated domains:

1. Define the typed worker recovery status and command protocol in Shell,
   preserving the existing worker's thread ownership and join semantics.
2. Refactor Desktop worker lifetime so Display and Session owners stay on the
   compositor thread while teardown is blocked; do not yet change the KMS
   disable policy in this step.
3. Make Session closure retryable at the owner boundary without consuming the
   owner on a failed borrow or close result. Preserve the existing
   `AureaSession` close-failure semantics; do not claim a libseat
   `CloseFailed` registration can be retried if the underlying handle has
   already been consumed.
4. Integrate the complete Display scanout-disable and resource-retirement
   sequence for all owned targets.
5. Only after each phase has an explicit failure-retention contract, connect
   the complete worker shutdown path and document terminal states.

Each step must be source-reviewed before the next. No tests, builds, formatting,
CI, ISO or hardware checks are part of this architecture-only sequence unless
explicitly authorized.

## 8. Explicit non-goals

This design does not:
- add multi-GPU activation or change primary-device admission;
- invent connector, mode, clone-group, plane or VRR policy;
- duplicate the existing video/display policy domains;
- treat event-token draining as proof of scanout disable;
- use process exit or object destruction as a hardware teardown mechanism;
- reintroduce Smithay or any Smithay dependency.

## 9. Current implementation status

The source currently has the ordered source-teardown hook, per-device Display
owner, event-token drain, per-output scanout-disable primitives and several
explicit resource-retirement APIs. The complete device-wide retirement path
and the Shell/Desktop retained-owner recovery protocol are not integrated.

This document records the required ownership contract only. It does not claim
that unresolved teardown is currently safe or implemented.


## 10. Shell event-loop constraint — 28 December 2026

Further source inspection of `ShellRuntime::run_event_loop_with_interactions`
shows that the current Shell event loop exits when the Shell lifecycle leaves
`Running`. The current application then requests compositor shutdown and
joins the compositor worker. The worker wrapper publishes Shell shutdown as
soon as its entry returns.

Consequently, a worker-only command receiver is insufficient: after normal
Shell shutdown, the Shell event loop that could present status and collect a
recovery decision has already stopped. A blocked worker waiting for a command
would make the join wait indefinitely without a live command producer.

The recovery protocol must therefore be integrated as a distinct Shell
lifecycle phase, not appended after the existing event loop:

- Shell must distinguish an ordinary shutdown request from a compositor
  teardown that has reported **Teardown blocked**.
- The Shell owner must continue a narrowly scoped recovery/status loop while
  the compositor worker retains Display and Session ownership.
- That loop must expose only structured state and typed commands; it must not
  gain access to hardware owners or their thread-confined resources.
- The worker may return and trigger the existing Shell shutdown publication
  only after it reports terminal teardown completion, or after a separately
  specified process-level fatal policy has been explicitly selected.
- The UI/runtime policy for presenting and resolving a blocked shutdown is
  not implemented. It must be designed before adding a blocking receive to
  the worker, otherwise Shell can deadlock on join.

This confirms the implementation order: first define the Shell lifecycle
transition and its event-loop behavior, then add the typed worker channel,
then connect Desktop's retained-owner state machine. Do not add a worker
command receiver in isolation.


## 11. Shell shutdown must be a two-phase lifecycle — 28 December 2026

Inspection of the current Shell source confirms that the shutdown event is
currently terminal for the Shell runtime:

- `ShellEvent::ShutdownRequested` is dispatched as `RuntimeCommand::Shutdown`.
- `ShellRuntime::handle_event` immediately calls `ShellRuntime::stop`.
- `stop` completes the desktop session stop, clears pending responses and
  consent state, and transitions `ShellLifecycle` to `Stopped`.
- The main application requests the compositor shutdown signal only after
  `run_event_loop_with_accessibility` returns, then joins the worker.

This ordering must change before a recovery command channel can be useful.
The Shell owner currently stops being an active coordinator before it knows
whether the compositor worker completed teardown or became blocked.

### Required lifecycle distinction

The Shell lifecycle needs a non-terminal shutdown-pending phase between
`Running` and `Stopped`. Its semantics must be:

1. A user/system shutdown request enters **Shutdown pending**; it is not yet
   equivalent to successful Shell stop.
2. The application signals the compositor worker to begin orderly teardown
   while retaining the Shell-side coordinator.
3. The coordinator stops accepting ordinary desktop interactions and does
   not continue normal application/session work. It remains alive only to
   receive typed worker lifecycle reports and issue explicitly permitted
   recovery commands.
4. A worker **Teardown blocked** report keeps the coordinator and worker
   alive. It must not be translated into Shell stop or worker join.
5. A worker **Teardown complete** report is the only normal transition that
   permits the Shell to finish stopping and join the already-terminating
   worker.
6. A worker panic, lost control channel or unexpected worker exit is an
   unresolved/fatal condition, not evidence of successful hardware release.

The recovery coordinator is a lifecycle mechanism, not a continuation of the
ordinary desktop event loop. It must not dispatch normal Shell interactions,
reopen applications, or imply that the Wayland compositor is still usable.
Whether the user receives a recovery UI, a system-level notification, or a
controlled operator-facing diagnostic is a separate UX/platform decision and
must be settled before implementation.

### Ordering invariant

The shutdown signal must be delivered to the worker before waiting for its
terminal report. The Shell coordinator must remain available until that
report arrives. The worker must not publish the ordinary terminal Shell
shutdown event merely because its entry returned with an error; it must
publish a typed terminal outcome first. The main thread must never call
`join` while the worker is waiting for a command that only that same main
thread can send.

### Implementation boundary

Do not change `ShellRuntime::stop` to mean both "begin shutdown" and
"shutdown completed". Keep those operations distinct. Introduce the
intermediate lifecycle state and its transition rules first; then define the
worker status/command messages and the coordinator loop against those rules.
Only after that should Desktop retain its hardware owners across a blocked
attempt.

This is an architecture decision, not an implementation claim. No source
code, tests, build, formatting, CI, ISO or hardware validation was changed
or run in this step.


## 12. Implementation checkpoint — Shell lifecycle groundwork

The first lifecycle slice is now present in the Shell source:

- `ShellState::ShutdownPending` is an explicit non-terminal state.
- `ShellLifecycle::begin_shutdown()` enters that state and is idempotent
  for duplicate shutdown requests.
- `ShellLifecycle::complete_shutdown()` is the only normal transition from
  `ShutdownPending` to `Stopped`.
- `ShellRuntime::handle_event()` routes shutdown requests through
  `begin_shutdown()`, quiesces the desktop session and cancels pending
  interactive responses.
- The ordinary Shell event loop stops processing desktop work once shutdown
  becomes pending.
- The application marks Shell stopped only after the compositor worker join
  returns successfully. Startup rollback retains its separate immediate-stop
  path.

This is lifecycle groundwork, not the recovery protocol. The application
currently requests worker shutdown and joins immediately after the ordinary
event loop exits. There is not yet a Shell-owned recovery/status loop, typed
worker report/command channel, or retained-owner behavior in Desktop. In
particular, the current Desktop worker still drops Display and closes Session
after a failed teardown; this remains unsafe and unresolved.

Therefore the implementation must not claim safe blocked-teardown handling.
The next slice must define the typed worker outcome/control protocol together
with the Shell recovery coordinator, so the Shell owner remains able to
receive reports and issue permitted commands before any worker-side blocking
receive is introduced.

No build, test, formatting, CI, ISO or hardware validation was run for this
checkpoint.


## 13. Session owner close API — retained-on-error groundwork

`SessionOwner::close` now borrows the owner mutably instead of consuming it.
A failed `RefCell` borrow or a reported unresolved registration therefore
does not consume the composition root's `SessionOwner` value at the method
boundary.

The API documentation also makes the underlying libseat limitation explicit:
when `AureaSession::close_all_devices` receives a libseat close failure, it
retains a `CloseFailed` marker, not the already-consumed libseat device
handle. A later call can report that unresolved marker; it cannot retry the
consumed libseat close operation. This must remain an unresolved outcome and
must never be reported as successful release.

This change is only an ownership-preserving API prerequisite. The current
Desktop worker still drops its local `SessionOwner` when the entry returns,
and still drops `DisplayDeviceOwner` after a failed Display teardown. The
worker recovery protocol and retained-owner loop are not implemented yet.
No claim of safe failed-teardown retention is made.

No build, test, formatting, CI, ISO or hardware validation was run.


## 14. Runtime preservation after failed domain teardown

`WaylandCompositorService::run_until_with_source_teardown` no longer closes
its domain source registry or unregisters the Wayland event sources when the
owner-thread teardown hook returns an error. It returns the combined dispatch
and teardown result while leaving the runtime on its owner thread and the
source registry open. The composition root can retain its domain owners,
repair the failed lifecycle step, and invoke the teardown method again.

This removes the runtime's previous unconditional forced source cleanup from
the failed-owner path. A domain owner must not be invalidated merely because
its teardown callback reported an error.

Important limitation: the current `run_native_compositor` caller has not yet
been migrated to a retained-owner recovery loop. It still returns after the
first teardown error, at which point ordinary Rust scope destruction will
drop its local owners and runtime. Therefore this runtime API change is a
necessary enabling contract, not completion of the worker-level quarantine
protocol. The next implementation step is to keep the runtime, Display owner,
and Session owner in a worker-owned recovery state until teardown succeeds
or a separately designed terminal policy takes responsibility.

No tests, builds, formatting, CI, ISO or hardware validation were run.


## 15. Display owner teardown progress — retryable local steps

`DisplayDeviceOwner::shutdown` now preserves progress across repeated calls
on the same owner-thread value:

- source unregistration is represented by the existing optional source ID;
- single- and multi-CRTC event-token drains may be revisited while the device
  remains Active, and the transition to Closing is performed only after both
  drains succeed;
- GBM removal retains the manager in the owner if its registration cannot be
  removed;
- the DRM descriptor is released only after GBM removal succeeds;
- Display close completion is retried while the lifecycle remains Closing,
  and is not invoked a second time after the lifecycle reaches Closed;
- the original Session token is consumed exactly once. If libseat close
  fails, the owner records an Unresolved result because AureaSession has
  already consumed the underlying handle and retained only its unresolved
  registration marker.

This makes the Display owner's local teardown steps progress-aware; it does
**not** yet make the system shutdown safe. The current
`run_native_compositor` still calls `drop(display_owner)` and proceeds to
Session close after the first error. No worker recovery coordinator currently
reinvokes `shutdown` while retaining the runtime, Display owner and Session
owner. The required Shell lifecycle protocol remains the prerequisite before
that behavior can be integrated without deadlocking Shell's join path.

No build, test, formatting, CI, ISO or hardware validation was run for this
checkpoint.


## 16. Worker/Shell recovery protocol — message contract

The source review of `app.rs`, `runtime/lifecycle.rs`,
`app/worker_context.rs` and `app/compositor_worker.rs` fixes the boundary
for the next implementation slice.

### Ownership and channel direction

The worker remains the sole owner of the runtime, Display and Session values.
The Shell thread receives and sends only typed lifecycle messages over
thread-safe channels. No `Rc`, `RefCell`, descriptor, Session token, GBM
manager or KMS resource crosses the channel.

The protocol has two independent directions:

- **Worker → Shell report:** startup-ready, teardown-blocked with a bounded
  diagnostic snapshot, teardown-complete, or worker-failed.
- **Shell → Worker command:** begin orderly shutdown, retry the currently
  blocked teardown phase, or select an explicitly defined terminal failure
  policy. A command must identify the blocked phase/generation it applies to;
  stale commands are rejected.

A report describes observed state; it is not itself proof that resources were
released. Only the worker may report teardown-complete, and only after Display
retirement and Session closure both return success.

### Required worker state machine

The worker protocol must distinguish at least:

1. **Starting** — owner-thread runtime construction and readiness publication.
2. **Running** — ordinary dispatch.
3. **ShutdownRequested** — stop normal dispatch and begin teardown.
4. **TeardownBlocked** — retain all owners, publish the failed phase and wait
   for an explicit Shell command without dropping those owners.
5. **Recovering** — re-enter only the failed/recoverable teardown operation;
   do not resume ordinary desktop dispatch.
6. **Complete** — publish terminal success, then return normally.
7. **Failed** — publish a terminal failure only under a separately specified
   policy; it must not be represented as successful hardware release.

A retry command is not permission to rerun already-consumed operations.
Each owner must expose its own progress and unresolved states. In particular,
a libseat close failure whose handle has been consumed is not retryable and
must remain an unresolved terminal condition until a platform-level recovery
policy is defined.

### Required Shell coordinator behavior

The ordinary Shell interaction loop must remain stopped after
`ShutdownPending`. A separate narrow coordinator loop must continue to
receive worker reports and deliver commands. It must not poll or dispatch
desktop interactions, accessibility updates, application services or normal
session work.

The main thread must not join the worker while the worker is in
TeardownBlocked. It may join only after receiving a terminal report and after
the worker has begun returning. A disconnected report channel, panic or
unexpected worker exit is a failure to establish teardown completion, never
an implicit success.

### Implementation order

1. Add the protocol types and channel ownership to the Shell worker context.
2. Add the narrow coordinator loop in the application entry point and keep it
   alive after the ordinary Shell event loop exits.
3. Change the worker wrapper so it publishes typed terminal outcomes and does
   not emit ordinary Shell shutdown merely because an entry returned with an
   error.
4. Integrate Desktop's retained-owner retry state machine on the worker thread.
5. Define explicit UX/platform policy for permanently unresolved hardware
   teardown before adding any automatic retry cadence or terminal escalation.

No worker blocking receive is permitted before steps 1–3 are connected.
No unbounded retry loop, implicit timeout-to-success, process-global owner,
resource leak or forced process termination may substitute for this protocol.

## 17. Shell protocol types and endpoint ownership

The first implementation slice adds `app/worker_protocol.rs` with typed
teardown phases, generation-bearing recovery tickets, bounded diagnostic
reports, and explicit retry commands. Its channel factory creates separate
worker and Shell endpoints. Only these lifecycle messages cross the thread
boundary; compositor resources remain worker-owned.

`CompositorWorkerContext` now owns the worker endpoint and exposes reporting
capabilities for blocked teardown, terminal completion and terminal failure.
It also exposes a recovery-command receive method, but no current worker path
calls that blocking method. The worker wrapper receives the endpoint, and
`app.rs` retains the complementary Shell endpoint for the lifetime of the
application call.

This is deliberately protocol plumbing, not the recovery coordinator. The
Shell endpoint is not yet consuming reports or sending commands; no retry
loop, generation allocator, terminal hardware-failure policy or retained-owner
worker loop is implemented. The current join behavior therefore remains
unchanged and this slice must not be interpreted as fixing teardown failure.

The diagnostic snapshot is capped at 512 Unicode characters before it is
sent. A retry command carries the exact phase and generation ticket; stale
ticket validation remains the responsibility of the coordinator/worker
integration that follows.

No build, test, formatting, CI, ISO or hardware validation was run.

## 18. Non-blocking Shell coordinator state machine

The Shell now has a dedicated `app/worker_coordinator.rs` state machine.
It owns the Shell-side channel endpoint, polls reports without blocking, keeps
the current blocked recovery ticket, rejects retry requests that are stale,
unsolicited or terminal, and marks terminal reports separately from channel
disconnection. A retry ticket is cleared only after its command is delivered.

The application entry point now retains this coordinator for the worker
lifetime. This is the Shell-side message-handling primitive needed by the
narrow post-event-loop coordinator.

The actual post-event-loop coordinator loop is intentionally not connected
yet. The worker wrapper still does not publish typed terminal reports, and
there is no user/platform decision surface for a permanently blocked teardown.
Connecting a blocking wait or an automatic retry here would either deadlock
the application or invent an unsafe recovery policy. The next slice must
change worker outcome reporting, then connect a coordinator loop that waits
for a terminal report while preserving the worker and Shell owners on
non-terminal blocked reports.

No build, test, formatting, CI, ISO or hardware validation was run.

## 19. Worker terminal outcome reporting — explicit completion proof

The compositor worker wrapper now retains a report sender independently of
the entry context and converts entry outcomes into typed terminal reports:

- an entry error publishes `Failed` with a bounded diagnostic;
- a panic publishes `Failed` before the panic is resumed for the joiner;
- a normal return without an explicit completion report is also `Failed`;
- a normal return is accepted only when the owner-thread entry has explicitly
  sent `TeardownComplete` after verifying that all owned resources were
  released.

The completion method marks a shared atomic acknowledgement only after the
typed completion message has been successfully sent. This prevents a plain
`Ok(())` from being interpreted as proof of hardware teardown.

The existing Shell shutdown event is still emitted as a wake/quiesce signal
for the ordinary event loop; it is not a terminal-success signal. The typed
worker report remains the authority for teardown outcome. The post-event-loop
coordinator has not yet been connected, and the current compositor entry has
not yet been migrated to call the completion method at the verified end of
its retained-owner teardown path. Consequently, its ordinary return is
conservatively reported as unverified failure until that integration lands.

No build, test, formatting, CI, ISO or hardware validation was run.

## 20. Completion publication moved to the worker wrapper

The completion acknowledgement is now an owner-entry assertion rather than a
terminal report. `CompositorWorkerContext::mark_teardown_complete()` only sets
the shared acknowledgement after the concrete entry has completed its
resource teardown. The worker wrapper publishes `TeardownComplete` only after
the entry has returned `Ok(())` and the acknowledgement is present.

This ordering prevents a later error or panic from following an already
published success report. A failure to deliver the terminal report is itself
returned as a worker error; the wrapper still emits the ordinary Shell
wake/quiesce event after resolving the outcome.

The Desktop `worker_entry.rs` marks completion only when its combined
setup/Runtime/Display/Session result is successful. Startup cancellation before
Session construction is also marked complete because that path acquired no
Session, Display or domain source resources.

This closes the false-positive completion window, but it does not yet solve
retention and retry after a failed Display teardown: `worker_entry.rs` still
drops the Display owner and closes Session after the first teardown attempt.
The Shell coordinator loop and worker-side recovery wait remain unconnected.
Do not interpret this slice as a complete teardown recovery implementation.

No build, test, formatting, CI, ISO or hardware validation was run.

## 21. Shell waits for typed worker terminal outcome

The ordinary Shell event loop now ends independently from compositor worker
termination. After requesting compositor shutdown, the application blocks on
the typed worker report channel instead of immediately joining the thread.
Only `TeardownComplete` permits the normal join-and-complete path.

A `Failed` report and report-channel disconnection are treated as errors; the
worker is joined only to reap its completed thread, and Shell does not mark
its lifecycle as successfully stopped. A `TeardownBlocked` report is
non-terminal: Shell records its phase/generation diagnostic and continues
holding the coordinator and worker handle. It does not join, drop the worker
or pretend that resources were released.

This removes the immediate join race and establishes a safe waiting boundary.
The worker does not yet publish `TeardownBlocked` from the concrete Display
and Session teardown path, and no user-facing retry decision surface is
connected. If a blocked report is emitted in this intermediate state, Shell
will wait rather than retry automatically. This is intentionally fail-safe,
but it is not yet a complete interactive recovery workflow.

No build, test, formatting, CI, ISO or hardware validation was run.


## 22. Desktop worker retains owners across explicit teardown retries

The native Desktop worker no longer drops `DisplayDeviceOwner` immediately
after a failed owner teardown and no longer proceeds directly to Session
closure after that failure. Runtime, Display and Session remain local to the
compositor owner thread while a failed Runtime/Display teardown is reported
to Shell with a generation-bearing recovery ticket.

The worker accepts only a `Retry` command carrying the exact ticket it
published. It then re-enters the owner-thread teardown hook; it does not
resume ordinary compositor dispatch. Display's own progress markers make
already completed sub-steps idempotent, while the Runtime keeps its source
registry and Wayland event sources available when the owner hook fails.

The worker distinguishes a dispatch failure from an owner teardown failure.
If dispatch failed but the owner teardown hook completed, Runtime has already
removed its sources and must not be entered a second time. The dispatch error
remains a failed worker outcome; it is not converted into teardown success.

After Display and the Session readiness source have been released, the worker
attempts Session closure. A libseat close failure remains non-retryable because
the underlying handle has been consumed and AureaSession retains only its
unresolved marker. It is not reported as successful teardown.

**Integration limitation:** the Shell application currently receives
`TeardownBlocked` and waits, but no user-facing recovery decision surface
sends `request_retry` yet. Therefore a blocked worker is retained safely
while the coordinator remains connected, but it cannot currently be resumed
through the running application. A disconnected coordinator or mismatched
command remains an error path and is not proof of resource release. The next
slice must connect a deliberate Shell recovery decision to
`WorkerCoordinator::request_retry`; no automatic retry cadence is introduced.

No build, test, formatting, CI, ISO or hardware validation was run.


## 23. Shell recovery policy injection point

The Shell application now exposes
`run_with_compositor_entry_and_recovery` and the
`TeardownRecoveryDecision` contract. The recovery policy is invoked on the
Shell owner thread after the ordinary desktop event loop has stopped. It
receives only the worker's bounded diagnostic and exact phase/generation
ticket; it never receives Display, Session, DRM, GBM or KMS resources.

The policy has two explicit outcomes:

- `Retry` asks the coordinator to deliver the exact currently blocked ticket
  through `WorkerCoordinator::request_retry`. The coordinator still rejects
  stale, unsolicited or terminal requests.
- `KeepBlocked` declines retry. The Shell retains its coordinator and worker
  handle, and the worker retains its thread-confined owners. No success state,
  timeout or automatic retry is inferred.

Existing application entry points select `KeepBlocked` by default. This is
deliberately fail-closed: adding the injection point does not invent an
automatic recovery policy or imply that a graphical recovery surface already
exists. A future Shell surface or platform supervisor can supply the policy
and collect an explicit operator decision.

The policy callback is synchronous and may itself wait for a decision from
its owning integration. Returning `KeepBlocked` means the current application
call remains in its non-terminal shutdown wait; it does not mean that the
worker is released or that shutdown completed.

**Remaining limitation:** the Session close failure path is still reported as
a terminal worker failure by the current Desktop entry. Since the libseat
handle has been consumed, it cannot be retried through the current command.
A dedicated unresolved-Session quarantine/terminal platform policy remains
necessary before claiming complete failure-safe shutdown.

No build, test, formatting, CI, ISO or hardware validation was run.

## 24. Session close failure — unresolved registration quarantine boundary

The current owner-thread path has a distinct terminal gap after Runtime and
Display teardown have succeeded:

- `SessionOwner::close()` borrows the retained `AureaSession` and calls
  `close_all_devices()`.
- `AureaSession::close_all_devices()` takes the registration map, attempts
  every still-open libseat device, and reinserts `CloseFailed` markers for
  failed closes. Existing `CloseFailed` markers are retained and reported
  again.
- The failed `libseat::Device` handle is consumed by the close attempt and is
  not retained. Re-entering `close_all_devices()` therefore cannot retry that
  close; it can only report the unresolved marker.
- If the owner is eventually dropped, `AureaSession::Drop` attempts
  best-effort closure of registrations still represented as `Open`, reports
  unresolved markers to stderr, and then allows the Session/Seat value to be
  destroyed. Drop cannot return a structured release result to the
  composition root.

The Desktop worker currently calls `session.close()` after Runtime and
Display teardown. If that call fails, the entry returns an error; the worker
wrapper reports terminal failure and the retained Session owner then leaves
scope. This is not a quarantine protocol and must not be described as one.
The Session's best-effort Drop path is not proof that the unresolved
registration has been released.

### Required safety boundary

A failed libseat close is not a retryable phase. The existing
`RecoveryCommand::Retry` must not be used to repeat it, and the worker must
not report `TeardownComplete`. No automatic retry cadence, timeout-to-success,
`mem::forget`, forced descriptor closure, process-global owner, or forced
process termination is an acceptable substitute.

A future quarantine implementation must retain the authoritative Session
owner on its owner thread while the platform-level disposition remains
unresolved. It must expose a distinct unresolved outcome to Shell and must
not offer a Retry action for the consumed close operation. The Shell-side
decision surface must distinguish at least:

- recoverable Runtime/Display teardown, where an exact-ticket retry may be
  meaningful;
- unresolved Session close, where retry is not meaningful and a separately
  designed platform disposition is required;
- confirmed teardown completion, which remains unavailable until every
  required release operation has actually succeeded.

The current Shell recovery callback offers only `Retry` and `KeepBlocked`.
It is a synchronous policy hook, not a persistent UI or supervisor channel:
after it returns `KeepBlocked`, the application waits for another worker
report, and there is no independent later command path in this API. Do not
claim that an external UI can resume this callback or send a later decision
through it.

### Decisions intentionally left open

This source audit does not establish a safe platform-level disposition for a
consumed libseat close failure. In particular, it does not establish whether
the process can safely continue, whether the seat can be reacquired, or what
user-visible intervention is required. Those choices require an explicit
platform/session policy and a defined owner lifetime; they must not be
inferred from Rust Drop behavior.

Until that policy is designed, the implementation must remain conservative:
preserve the distinction between unresolved and released, surface the
terminal failure, and do not claim failure-safe shutdown. No code change is
made by this decision record.

No build, test, formatting, CI, ISO or hardware validation was run.
## 25. Quarantine must be a worker lifetime state, not an error return

The current source audit confirms that the retained-owner guarantee stops at
the SessionOwner method boundary:

1. SessionOwner::close(&mut self) leaves its Rc<RefCell<AureaSession>>
   reachable when close_all_devices() reports an unresolved registration.
2. run_native_compositor() currently stores that result in close_result,
   combines it into the final result and returns Err.
3. The Shell worker wrapper converts every entry Err into a terminal
   WorkerReport::Failed.
4. The worker entry then leaves scope, dropping SessionOwner; the Session's
   Drop implementation performs only best-effort cleanup and reports
   unresolved markers to stderr.

Therefore the current path does not retain Session ownership after a failed
libseat close. The fact that close() takes &mut self is necessary but
not sufficient.

### Required state distinction

A future implementation must represent these outcomes separately:

- RecoverableBlocked — a Runtime or Display operation failed while its
  owner still has a meaningful retry operation. The existing exact-ticket
  retry model may apply.
- SessionUnresolved — ordinary Runtime/Display teardown has reached its
  required boundary, but one or more Session registrations have an
  unresolved close result. This state is non-retryable with the current
  consumed libseat handle.
- TeardownComplete — all required owner operations have succeeded. This
  must never be emitted for SessionUnresolved.
- WorkerFatal — the worker can no longer preserve its owner-thread
  invariants, such as an unrecoverable panic or loss of the control channel.
  This is a failure to guarantee retention, not successful release.

SessionUnresolved must be a non-returning owner-thread lifecycle state until
an explicit platform disposition has been designed and authorized. In that
state, the worker retains SessionOwner and the underlying AureaSession; it
does not call close() again, does not drop the owner, and does not accept the
existing Retry command as a resolution.

### Shell coordination requirements

The Shell must receive a distinct non-terminal unresolved report and keep the
worker handle and coordinator alive. The current two-choice policy
(Retry / KeepBlocked) is insufficient to resolve this state safely:
Retry is invalid, while KeepBlocked merely leaves the synchronous
application call waiting for another report. It is not a later decision
channel or a user interface.

No acknowledgement command, owner-release command, process-exit command or
seat-reacquisition command is defined here. Adding one before its platform
semantics are reviewed would turn a message into an unsafe authorization to
destroy or abandon the only remaining Session owner.

### Owner-thread and failure constraints

- The libseat Seat remains on its existing non-Send owner thread.
- The Shell receives only a typed state and bounded diagnostic, never a
  Seat, Device, descriptor or owner reference.
- The unresolved worker must not resume normal compositor dispatch.
- The worker must not spin, retry the consumed close, or infer success from a
  timeout.
- A panic or control-channel loss cannot be represented as retained
  quarantine; it must remain an explicit failure to preserve the owner.
- Process termination and seat reacquisition remain undecided platform
  policies, not implicit fallbacks.

### Implementation gate

Do not implement the new report/command variants until the platform owner
lifetime and terminal disposition are specified. The next design decision is
who has authority to resolve SessionUnresolved and what evidence is required
before the owner may be destroyed. Until then, the current code remains
known-incomplete: it reports failure truthfully, but it does not retain the
Session owner after that failure.

No code change, build, test, formatting, CI, ISO or hardware validation was
performed in this section.
## 26. Authority boundary for an unresolved Session

The existing ownership contracts assign the authoritative AureaSession and
its libseat Seat to the Desktop composition root on the owner thread. Shell
owns presentation and lifecycle coordination; it does not own Seat, device
registrations or the authority to declare them released. AURORA Runtime
owns service lifecycle ordering, not libseat registration closure.

### Decision

1. The Desktop composition root remains the sole authority that may operate
   on or destroy the authoritative AureaSession.
2. The Shell may observe a bounded unresolved-state report, keep the worker
   and coordinator alive, and present diagnostics. It must not receive a
   Session handle, descriptor, or command that directly destroys the owner.
3. The existing Retry command is valid only for a currently blocked
   operation whose owner contract explicitly says it is retryable. It is
   invalid for a consumed-on-error libseat close.
4. No owner-release, acknowledge-and-drop, reopen-device, seat-reacquire,
   or process-exit command is authorized by this decision.
5. No actor may convert SessionUnresolved into TeardownComplete without
   new evidence from a separately reviewed platform contract.

### What can and cannot resolve the state

A new open of the same device path is not a resolution: it creates a new
registration and says nothing about the previous registration. Repeating
close_all_devices() is also not a resolution when the only remaining record
is CloseFailed and the original libseat::Device handle has been consumed.
Drop is a best-effort fallback and cannot provide structured proof.

The repository does not currently define a platform supervisor protocol
that can establish backend revocation, reacquire the seat, or authorize
destruction of an unresolved owner. It would be unsafe to invent one in the
Shell worker protocol. The exact external authority, evidence required,
and user-visible escalation path therefore remain an explicit platform
design blocker.

Until that blocker is resolved, the only truthful in-process behavior is
to keep the Session owner on its owner thread in a non-dispatching
unresolved state and report that orderly shutdown is incomplete. This
preserves ownership but intentionally does not promise that the application
can finish shutting down. It is not a production-complete recovery policy.

### Conditions for a future resolution protocol

A future platform-level resolution design must specify, before code is
added:

- which component has authority to make the decision and how that authority
  is authenticated and bound to this exact Session generation;
- what backend-specific evidence proves that the old registration and all
  access paths are no longer usable;
- how outstanding consumer descriptors and dependent workers are proven
  quiesced, rather than merely assumed gone;
- whether the libseat backend supports any documented recovery or
  revocation acknowledgement for this exact failure class;
- how the owner thread remains alive until the resolution is completed;
- what happens if the supervisor, control channel, or owner thread fails;
- how the final outcome is recorded without representing uncertain cleanup
  as successful release.

No generic supervisor, cross-thread Seat access, forced descriptor close,
forced process termination, indefinite automatic retry, or silent owner
drop is selected here. The design must be reviewed against the supported
libseat backend contract and the actual consumer graph before an
implementation is authorized.

No code change, build, test, formatting, CI, ISO or hardware validation was
performed in this section.
## 27. Preserve per-registration close diagnostics in Aurea Session

The Session implementation previously retained only a CloseFailed marker
after libseat consumed a device handle and returned an error. The original
error text was returned to the immediate caller but was not retained with
the registration record. A later close_all_devices() pass could therefore
report only a generic previous-failure message, and Drop could report only
that the registration remained unresolved.

The Session owner now retains the diagnostic string alongside each
CloseFailed registration. A failed close_device() stores the original
libseat error text before returning. close_all_devices() preserves prior
diagnostics, records errors for newly failed registrations, and returns an
aggregate diagnostic naming every unresolved registration encountered in
that pass. Drop includes the retained diagnostic in its best-effort stderr
report.

AureaSession also exposes unresolved_close_failures(), returning a snapshot
of registration IDs and diagnostic strings through the public
SessionDeviceCloseFailure value. The snapshot is observational only: it
does not expose Seat, Device, descriptors, internal registration records or
a retry operation. The ID is the Session-local registration identity, not
a hardware identity or a globally stable identifier.

This change improves post-failure observability and prevents the first
close error from being erased by a later generic retry attempt. It does not
make the consumed libseat close retryable, prove backend release, provide a
quarantine owner lifetime, or resolve the platform disposition defined as
open in sections 25 and 26.

No build, test, formatting, CI, ISO or hardware validation was run.
## 28. Typed Session teardown diagnostics at the Desktop boundary

The Session library now exposes registration-local unresolved-close
snapshots. Desktop composition converts those snapshots into
SessionTeardownReport and SessionTeardownIssue values. Each issue records
the Session-local registration ID, lifecycle phase, responsible owner,
outcome, retryability classification and retained diagnostic.

The report is observational. It contains no libseat Device, Seat, file
descriptor, path, or command capability. The Desktop SessionOwner remains
the only component able to query the authoritative Session and construct
the report. The report's diagnostic_summary() is intended for local
composition diagnostics; any future forwarding to Shell must still apply
an explicit redaction and bounded-size policy.

The initial classification is deliberately narrow: a consumed libseat
device-close failure is Unresolved and NotRetryable under the current
repository contract. This is not a claim that the backend resource has
been revoked or released. Other teardown phases must receive their own
typed classifications rather than being coerced into this Session issue
type.

The structured report is now available from SessionOwner, but the worker
lifetime quarantine and a distinct Shell SessionUnresolved report remain
unimplemented. The existing worker still has a terminal failure path after
Session close failure; this change does not close that lifecycle gap.

No build, test, formatting, CI, ISO or hardware validation was run.
## 29. Quarantine entry and retention contract — implementation remains gated

The source trace confirms the remaining lifetime defect: after
SessionOwner::close() returns an unresolved registration error,
run_native_compositor() combines that error into its final io::Result and
returns. The worker wrapper then publishes WorkerReport::Failed; the entry
stack unwinds and drops SessionOwner. The structured SessionTeardownReport
introduced in section 28 is not yet connected to this failure path.

### Required behavior once the platform gate is lifted

1. The Desktop composition root detects unresolved_close_failures() after
   the close attempt and builds the typed SessionTeardownReport while it
   still owns SessionOwner.
2. It must not call close_all_devices() again for those consumed handles.
3. It must stop normal compositor dispatch and retain SessionOwner,
   AureaSession and all other still-owned lifetime guards on the original
   owner thread.
4. It must publish a distinct non-terminal SessionUnresolved observation
   to Shell. That observation is diagnostic only and carries no resource
   handle, descriptor, retry ticket or owner-release authority.
5. The worker must not return from its entry point while unresolved
   ownership is being retained. TeardownComplete must remain impossible.
6. Shell must retain the worker handle and must not run the ordinary join
   path or convert this observation into a successful shutdown.

### Control-channel and process-lifetime constraints

The current RecoveryCommand::Retry protocol cannot be reused for this
state. A consumed libseat close has no retry operation, and a stale or
unsolicited retry must not release the owner. A disconnected Shell channel
also cannot authorize owner destruction. Any future waiting mechanism must
retain the owner even when the Shell endpoint disappears; it must not
return an error merely because the observer has disconnected.

This describes a deliberate non-dispatching retained-owner state, not a
complete application shutdown policy. The process may remain unable to
finish orderly shutdown until a separately reviewed platform authority
provides valid backend-specific evidence and a disposition. No timeout,
Drop fallback, process exit, new open of the same path, or generic retry
may be interpreted as that evidence.

### Gate remains open

This section records the worker-lifetime contract but does not implement
the new Shell report or the quarantine wait state. The authority, evidence
and final disposition required by sections 25 and 26 remain unspecified.
Implementation must wait for that platform decision; otherwise a
diagnostic protocol could accidentally become an unsafe owner-release
mechanism.

No code change, build, test, formatting, CI, ISO or hardware validation was
performed in this section.
## 30. libseat 0.2.4 evidence boundary and backend-specific disposition gate

The pinned Rust dependency is libseat 0.2.4. Inspection of its upstream
tagged source establishes the following API facts:

- Seat::open() delegates to libseat_open_seat(). Its documented selection
  behavior uses LIBSEAT_BACKEND when set; otherwise libseat selects the
  first backend that successfully opens. The Rust Seat API does not expose
  a getter identifying which backend was actually selected.
- SeatRef::close_device(Device) consumes Device by value and returns only
  Result<(), Errno>. The wrapper forwards the libseat_close_device()
  result. It does not expose a post-error registration query, a retry token,
  or a backend revocation receipt.
- Device contains a libseat device ID and raw descriptor value. The wrapper
  has no Drop implementation that could report a structured close result.
- Seat::drop() calls libseat_close_seat() and ignores its return value. It
  cannot be used as evidence that each unresolved device registration was
  individually closed or revoked.
- The public open_device() documentation notes that a device may be
  revoked in some situations, including a forced session switch. It does
  not define a backend-independent way to query that revocation after a
  close error.

### Consequences for AureaOS

1. An Errno returned by close_device() is evidence that the close request
   failed, not evidence that the device remains open and not evidence that
   it was successfully revoked. The state remains Unknown/Unresolved.
2. A new Seat::open() cannot be treated as recovery of the previous Seat.
   Backend selection may differ when automatic selection is used, and a
   new session does not prove the old registration's disposition.
3. The current public Rust API cannot by itself authorize conversion of
   SessionUnresolved into Released or TeardownComplete.
4. Seat destruction is a final libseat seat-close operation with no
   per-registration success report. It is not a substitute for proof of
   individual registration release.

### Required platform decision before quarantine implementation

The supported deployment must define its backend policy before a
backend-specific disposition protocol can be implemented:

- whether AureaOS will require an explicitly configured libseat backend
  instead of accepting automatic backend selection;
- which backend(s) are officially supported and what authoritative
  backend-side evidence, if any, can establish forced revocation or
  release for one exact device registration;
- how the selected backend identity and session generation are captured
  at acquisition time without guessing from environment variables after
  the fact;
- what the platform does when the backend provides no such evidence;
- who, within the platform composition authority, may accept that evidence
  and authorize the final owner disposition.

The Desktop composition root remains the sole in-process owner and
coordinator. This does not create a generic supervisor and does not grant
Shell authority to release the Session. If a supported backend cannot
provide sufficient evidence, the state remains unresolved; AureaOS must
not manufacture a successful outcome.

No backend-specific recovery, retry, forced close, owner-release command,
or process-termination policy is selected by this section. The gate remains
open until supported backend policy and evidence are explicitly chosen.

### Upstream API references

- libseat 0.2.4 Rust source, Seat::open, SeatRef::close_device and
  Seat::drop: https://github.com/PolyMeilex/libseat-rs/blob/v0.2.4/src/lib.rs
- libseat 0.2.4 Seat API: https://docs.rs/libseat/0.2.4/libseat/struct.Seat.html
- libseat 0.2.4 Device API: https://docs.rs/libseat/0.2.4/libseat/struct.Device.html

No code, build, test, formatting, CI, ISO or hardware validation was run.

## 31. Native libseat linkage and deployment provenance

Inspection of the pinned Rust wrapper's matching v0.2.4 source and the workspace lockfile reveals a second backend-policy boundary:

- Cargo.lock pins the Rust crate `libseat` to 0.2.4 and `libseat-sys` to 0.2.0. These versions describe the Rust bindings, not the native libseat implementation installed on the target system.
- The `libseat-sys` 0.2.0 build script calls `pkg_config::probe_library("libseat")`. It discovers a system `libseat` installation through pkg-config; it does not build or vendor a pinned native libseat implementation.
- The Rust wrapper's optional custom logger also probes `libseat` through pkg-config. No backend selection or backend identity is added by that logger path.
- Consequently, the current Cargo.lock alone cannot establish the native libseat version, build-time backend set, runtime backend implementation, or package provenance on an AureaOS installation.

### Required deployment provenance

Before choosing a backend-specific recovery policy, AureaOS packaging must define and record at least:

1. The exact native libseat package/build version and source revision used by the image or supported host environment.
2. The compile-time backend set and relevant build options of that native libseat build.
3. The runtime backend selection policy, including whether automatic fallback is permitted.
4. The supported backend identity and its versioned behavior contract.
5. The evidence source available for device close failure, forced revoke, session loss and final resource disposition.

Do not infer any of these values from the Rust crate version or from the developer workstation's installed package. The repository currently contains no AureaOS native libseat package lock/provenance record in the inspected Session manifest or Cargo.lock.

### Architecture consequence

Backend policy is partly a distribution/build-system decision, not merely a Rust Session API decision. The Session layer can record the configured policy and session generation, but it cannot truthfully claim the actual backend or native implementation identity unless the platform integration provides an authoritative source for those facts.

No dependency change, package pin, backend restriction, code change, build, test, formatting, CI, ISO or hardware validation was performed.

## 32. Fedora logind backend: PauseDevice completion precedes consumer quiescence

The AureaOS Live service unit explicitly sets `LIBSEAT_BACKEND=logind`, and
the Live-image validator requires that exact setting. This is stronger than
a generic default-selection policy: the current Live profile intends to use
the logind backend. It does not by itself prove which native libseat build
or backend implementation is present in every resulting image.

Inspection of the upstream seatd/libseat 0.9.3 tagged source
(`libseat/backend/logind.c`) establishes these backend-specific behaviors:

- On a logind `PauseDevice` signal with type `pause`, the backend calls
  `set_active(session, false)`. That invokes the registered libseat
  `disable_seat` listener callback.
- After that callback returns, the backend itself calls logind's
  `PauseDeviceComplete` method for the device. It does not wait for a later
  call to the Rust wrapper's `SeatRef::disable()`.
- In this backend, `disable_seat()` is a no-op that returns success.
- The source comments explicitly describe the current behavior as assuming
  that the disable handler closes everything immediately; it identifies
  deferred PauseDevice completions as the more correct design direction.
- A `force` pause is treated differently: access has already been removed
  and the backend relies on the subsequent Active-session property change.
- A `gone` event means device removal and is not the graceful pause path.

### Consequence for the current AureaSession callback

The current AureaSession callback only translates `SeatEvent::Disable`
into a queued `SessionEvent::Pause`. Consumer quiescence occurs only after
`seat.dispatch(0)` returns and the composition coordinator later handles
the queued event.

For the logind backend described above, this means the callback returns
before Input/Display participant teardown runs, and the backend sends
`PauseDeviceComplete` immediately afterward. A later
`AureaSession::acknowledge_disable()` call cannot retroactively delay or
gate that already-sent per-device completion; the backend's
`disable_seat()` implementation is a no-op.

Therefore the existing deferred-acknowledgement design does not establish
the required logind PauseDevice ordering. The source-level separation
between callback and consumer work avoids RefCell reentrancy, but it does
not by itself satisfy logind's PauseDevice completion contract.

### Required correction gate

Before composing production Input/Display participants under the Live
logind profile, the architecture must choose and verify a compatible
protocol that can quiesce consumers before the logind backend sends
PauseDeviceComplete. Options must be evaluated against the actual pinned
native libseat build and logind API behavior; do not assume that moving
`Seat::disable()`, adding a timer, or adding another event loop solves it.

The correction must explicitly cover:
- graceful `pause` versus forced `force` and physical `gone`;
- how the logind backend callback can coordinate consumer quiescence without
  deadlocking or re-entering the Session RefCell;
- whether the selected libseat API/backend offers a supported deferred
  completion mechanism, or whether the integration strategy must change;
- how failures and logind's response deadline are represented without
  falsely claiming graceful quiescence.

Until this is resolved, do not claim that `acknowledge_disable()` gates
logind's PauseDeviceComplete, and do not enable production participant
orchestration on the assumption that it does.

### Source references

- AureaOS Live unit:
  `tools/iso/systemd/aurea-desktop.service`
- Live-image invariant:
  `tools/iso/validate-live-image.sh`
- seatd/libseat 0.9.3 logind backend:
  https://github.com/kennylevinsen/seatd/blob/0.9.3/libseat/backend/logind.c
- Fedora 45 libseat package metadata:
  https://www.rpmfind.net/linux/RPM/fedora/45/x86_64/s/seatd-0.9.3-2.fc45.x86_64.html

No code, build, test, formatting, CI, ISO or hardware validation was run.

## 33. Fedora 45 package pin and seatd backend comparison

The earlier native-libseat provenance question is now narrower for the
current Fedora deployment baseline. Fedora's package metadata identifies
the Fedora 45 x86_64 build as `libseat-0.9.3-2.fc45`; the matching
`libseat-devel` package has the same NEVRA. Fedora's changelog records
the upstream 0.9.3 update and the later Fedora 45 mass rebuild. The
upstream tag `0.9.3` is therefore the source revision relevant to the
current Fedora 45 baseline, subject to confirming the exact RPM build
provenance at image-build time.

The Live image manifest includes the `libseat` runtime package. It does
not currently list the separate `seatd` daemon package. The desktop unit
continues to select `logind` explicitly.

### Candidate alternative: libseat seatd backend

The same upstream 0.9.3 source shows a materially different disable
handshake for the seatd backend:

- The seatd daemon deactivates the active client's device access and marks
  that client `CLIENT_PENDING_DISABLE`, then sends the Disable event.
- The libseat seatd backend invokes the application's Disable callback.
- When the application later calls `Seat::disable()`, the backend sends
  `CLIENT_DISABLE_SEAT` and waits for `SERVER_SEAT_DISABLED`.
- The daemon accepts that acknowledgement only for a client in
  `CLIENT_PENDING_DISABLE`, marks it disabled, and only then proceeds with
  client activation/session switching.
- The seatd server source explicitly retains device file descriptions across
  deactivation because DRM contexts may require the exact same open file
  description to remain valid.

This is a genuine acknowledgement handshake, unlike the logind 0.9.3
backend's immediate `PauseDeviceComplete` call and no-op `disable_seat()`.
It is a candidate for evaluation, not an adopted backend decision.

### Consequences and unresolved differences

The seatd path does not simply make the existing logind design correct by
changing one environment variable. Its lifecycle semantics differ:

1. The daemon deactivates device access before delivering the Disable event.
   Participant code must treat access as revoked immediately and stop
   issuing I/O.
2. DRM file descriptions may need to remain open and stable across the
   inactive interval. The current generic pause contract's requirement to
   drop every duplicate descriptor and close every Session registration
   cannot be applied blindly to this backend.
3. The separate `seatd` daemon, its service lifecycle, socket permissions,
   VT ownership, startup ordering, failure recovery and image package
   inclusion would need explicit design and qualification.
4. The current Live image's explicit `logind` selection and PAM/logind
   session integration would need a deliberate deployment decision; do not
   silently switch the product baseline.
5. The backend's synchronous `Seat::disable()` handshake must be tested
   for deadlock and event-loop progress with the actual AureaOS owner-thread
   integration before it can be accepted.

### Current decision

Keep `logind` as the existing Fedora Live profile selection. Do not switch
to seatd, add the daemon package, add a second seat manager, or change
AureaSession's backend policy in this step.

The next design review must compare:
- a narrowly maintained libseat/logind integration change that defers
  per-device PauseDeviceComplete until owner-thread participants have
  quiesced;
- adopting the seatd backend with its separate daemon and stable-device-FD
  pause semantics;
- any supported upstream mechanism that provides equivalent ordering
  without an AureaOS-maintained native fork.

The selected path must preserve one authoritative Session owner, avoid
cross-thread Seat access, and define `pause`, `force`, `gone`, resume,
device identity, FD lifetime and failure reporting explicitly.

### Source references

- Fedora 45 libseat package:
  https://packages.fedoraproject.org/pkgs/seatd/libseat/fedora-45.html
- Fedora 45 libseat-devel package:
  https://packages.fedoraproject.org/pkgs/seatd/libseat-devel/fedora-45.html
- Fedora 45 seatd daemon package:
  https://packages.fedoraproject.org/pkgs/seatd/seatd/fedora-45.html
- Upstream libseat 0.9.3 logind backend:
  https://github.com/kennylevinsen/seatd/blob/0.9.3/libseat/backend/logind.c
- Upstream libseat 0.9.3 seatd backend:
  https://github.com/kennylevinsen/seatd/blob/0.9.3/libseat/backend/seatd.c
- Upstream seatd 0.9.3 daemon client and seat lifecycle:
  https://github.com/kennylevinsen/seatd/blob/0.9.3/seatd/client.c
  https://github.com/kennylevinsen/seatd/blob/0.9.3/seatd/seat.c

No code, package, service, backend-selection, build, test, formatting, CI,
ISO or hardware change was made.

## 34. DRM descriptor lifetime across logind pause and resume

This section compares the actual AureaOS descriptor ownership graph with the
systemd logind protocol. It is an architecture finding, not a runtime test.

### Current AureaOS descriptor ownership graph

The source currently establishes this ownership chain:

1. `AureaSession::open_device()` obtains one `libseat::Device`, validates
   its access/status/descriptor flags, clones its FD into an owned
   `SessionDevice`, and retains the original `libseat::Device`
   registration inside AureaSession.
2. `DisplayDeviceOwner::register()` clones the SessionDevice descriptor
   into `LinuxDrmDevice<OwnedFd>`.
3. `GbmDeviceManager::register()` creates its own GBM device registration
   from the already admitted DRM descriptor; it does not open the card node
   or obtain a separate Session registration.
4. The DRM event source is created from the Display DRM wrapper and
   registered on the compositor loop.
5. The Display owner also retains the original `SessionDevice` token.

The descriptor graph is therefore at least:
- the original backend/libseat device FD held by `libseat::Device`;
- the SessionDevice owned duplicate;
- the Display DRM wrapper duplicate;
- the GBM-owned device/FD resources created from the DRM wrapper;
- any additional FD references held by GBM/driver internals.

The exact internal GBM duplicate count and kernel-driver reference graph
must be confirmed from the relevant GBM implementation and runtime
instrumentation; this source audit does not infer a fixed count.

The normal Display shutdown order is correctly explicit in the current
owner: unregister the DRM event source; drain/cancel pending KMS routes;
begin Display close; remove and drop GBM; drop the DRM wrapper; complete
Display close after descriptor release; finally return the SessionDevice
token to AureaSession to close the original libseat registration.

This is a sound normal-close ownership order. It is not a complete logind
pause/resume protocol.

### What logind promises

The systemd login1 API specifies:
- `PauseDevice("pause")` is a request to pause within a limited interval;
  the controller must call `PauseDeviceComplete()`.
- `PauseDevice("force")` is an asynchronous notification that access was
  already revoked.
- `PauseDevice("gone")` indicates physical removal; no
  `ReleaseDevice()` is required.
- `ResumeDevice()` carries a new open file descriptor. The controller
  should switch to that new descriptor and close the old one; the two are
  not generally guaranteed to refer to the same underlying open file
  description.
- A session Active property alone is not proof that every device is resumed;
  a device may remain paused while the session is Active.

### What the selected libseat 0.9.3 logind backend exposes

Inspection of upstream seatd/libseat 0.9.3
(`libseat/backend/logind.c`) shows that the backend:
- calls logind `TakeDevice()` and duplicates the returned FD;
- registers a D-Bus match for `PauseDevice`;
- registers a D-Bus match for session `PropertiesChanged`;
- translates session Active property changes into libseat Enable/Disable
  callbacks;
- does not register a `ResumeDevice` D-Bus signal match in this source;
- does not expose a per-device ResumeDevice callback or a replacement-FD
  handoff through the Rust libseat 0.2.4 API.

The public Rust wrapper's `SeatEvent` contains only Enable and Disable.
Its `Device` is an owned wrapper around the original libseat device ID and
raw FD; the API does not provide a replacement-device-FD event or method to
atomically swap a device's underlying FD after ResumeDevice.

Consequently, AureaOS cannot implement the documented logind replacement-FD
handoff using only the currently pinned `libseat = 0.2.4` API and the
inspected upstream native backend. A session Enable callback is not
sufficient evidence that the old DRM descriptor is valid for reuse.

This is a second independent logind integration blocker, in addition to
PauseDeviceComplete ordering.

### Required Display policy by event

**Graceful pause (`pause`):**
- stop new KMS submissions and new Display resource acquisition immediately;
- stop the DRM event source from dispatching new work;
- resolve or cancel in-flight page-flip and atomic transactions using
  backend/driver-supported outcomes;
- disable or relinquish scanout only through a proven protocol that is
  valid before PauseDeviceComplete;
- do not close/reopen the DRM registration merely to simulate pause;
- report quiescence only when all users of the old descriptor are known
  safe for the backend's pause semantics.

**Forced pause (`force`):**
- treat access as already revoked, not as a graceful window;
- stop submissions and mark all in-flight results potentially indeterminate;
- do not infer that every duplicated userspace FD has been closed;
- invalidate the current Display device generation and keep Display
  unavailable until a supported recovery path supplies and validates
  usable device access.

**Device removal (`gone`):**
- invalidate the device identity/generation and stop all dependent work;
- do not issue `ReleaseDevice()` for the removed registration as though
  it were a normal pause;
- retire userspace resources only through safe driver-supported teardown;
- treat reappearance as a new device observation and new admission.

**Resume:**
- do not reactivate the old Display generation merely because the session
  Active callback arrived;
- require a fresh, authoritative descriptor for the resumed device;
- validate device identity, access mode, descriptor flags and DRM
  capabilities before creating a new Display generation;
- recreate GBM and KMS resources against that new descriptor;
- rebuild event-source registration and output/scanout state from fresh
  discovery; do not reuse old framebuffer, mode-blob, page-flip or event
  tokens unless their driver contracts explicitly prove they remain valid.

### Architectural decision gate

The current libseat abstraction does not expose enough per-device protocol
to prove both the logind PauseDevice completion order and replacement-FD
resume semantics for DRM. Do not paper over this by retaining the old FD,
reopening `/dev/dri/cardN` directly, using a raw `dup()`, or treating
`Enable` as a replacement descriptor.

Before enabling production Display pause/resume under logind, choose and
source-verify one of:
1. an upstream-supported libseat extension that exposes per-device pause,
   resume and replacement-FD handoff with the required completion ordering;
2. a narrowly maintained native integration layer implementing the
   documented login1 protocol while retaining one AureaOS Session authority;
3. a deliberately different backend whose descriptor lifetime and
   pause/resume contract are explicitly adopted and whose deployment
   services are qualified.

The chosen path must define how libseat registrations are released, how
replacement FDs are transferred to Session/Display without cross-thread
ownership, and how all GBM/KMS consumers switch atomically before the old
FD is closed. No direct DRM node open outside AureaSession is permitted.

### Sources

- systemd login1 API, PauseDevice/ResumeDevice semantics:
  https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.login1.html
- systemd login1 XML source:
  https://github.com/systemd/systemd/blob/main/man/org.freedesktop.login1.xml
- libseat 0.9.3 logind backend:
  https://github.com/kennylevinsen/seatd/blob/0.9.3/libseat/backend/logind.c
- Rust libseat 0.2.4 API:
  https://github.com/PolyMeilex/libseat-rs/blob/v0.2.4/src/lib.rs
- AureaOS session device ownership:
  `Aurea-Platform/aurea-session/src/session/device_access.rs`
  `Aurea-Platform/aurea-session/src/device.rs`
- AureaOS Display device owner:
  `components/aurea-desktop/src/composition/display/owner.rs`
- AureaOS Display runtime:
  `Aurea-Platform/aurea-display/src/device.rs`

No code, build, test, formatting, CI, ISO or hardware validation was run.


## 35. Session Pause acknowledgement is not yet safe with a live Display owner

A fresh source trace found a concrete integration mismatch between the current Session dispatch adapter and the current Desktop worker composition.

- `SessionOwner::register()` registers a Calloop callback that invokes `dispatch_session_events()`.
- `dispatch_session_events()` currently treats the participant inventory as empty and immediately calls `AureaSession::acknowledge_disable()` for every queued `SessionEvent::Pause`.
- After Session registration, `run_native_compositor()` admits a DRM card and may construct a live `DisplayDeviceOwner`; that owner holds a SessionDevice token, DRM descriptor duplicate, GBM device and DRM event-source registration.
- The Session callback has no reference to the Display owner and collects no Display quiescence outcome before acknowledging Pause.

Therefore the comment that the current participant set is empty is only valid before Display admission. It is not a valid invariant for the full worker lifetime. A live Display consumer can exist when a later Disable/Pause transition is dispatched, while the current callback still acknowledges it as if no consumers existed.

### Required correction boundary

The next implementation must separate Session event collection from transition acknowledgement and make the worker-thread composition root the coordinator. The Session readiness callback may dispatch libseat and enqueue typed transitions, but it must not acknowledge Pause itself. After the callback returns and the Session borrow is released, the composition root must:

1. observe the exact Pause transition and its Session generation;
2. stop new work for every admitted participant;
3. request participant-specific quiescence and collect typed outcomes, including partial failures;
4. acknowledge Disable only if the selected backend's protocol and every participant outcome permit it;
5. keep the session inactive and report a blocked outcome if any participant cannot prove quiescence.

The Display participant must own its own quiescence policy; the composition root only coordinates the result. It must not pretend that ordinary shutdown is equivalent to graceful pause, and it must not close/reopen a DRM registration to simulate a backend protocol that libseat does not expose.

### Resume boundary

An Activate event must not automatically reactivate the previous Display generation. The Display owner needs a backend-supported fresh descriptor handoff, identity validation and a new resource generation. The currently pinned libseat API/backend evidence does not establish a per-device replacement-FD handoff for logind; the limitation recorded in section 34 remains in force.

### Implementation gate

Do not add an empty participant list that can be bypassed after Display admission, and do not call `acknowledge_disable()` from the Session readiness callback. Before implementing the coordinator, define the typed participant interface and its owner-thread lifetime against the actual Display and future Input owners. Keep the backend-specific PauseDevice completion and replacement-FD limitations explicit; a later acknowledgement call must not be described as proof that logind's per-device completion was delayed.

This section records a source-backed integration defect and the required correction boundary. It does not claim that a real hardware pause occurred. No code, build, test, formatting, CI, ISO or hardware validation was performed.


## 36. Runtime dispatch boundary required by the Session coordinator

The source trace of `WaylandCompositorService::run_until_with_source_teardown()` establishes that the current runtime exposes only two composition callbacks: a shutdown predicate evaluated before each dispatch, and one teardown hook after the dispatch loop exits. It does not expose a composition callback after each successful event-loop dispatch.

The Session readiness source currently calls `dispatch_session_events()` inside Calloop. That function receives the queued `SessionEvent` values only after `AureaSession::dispatch()` returns, but it currently consumes them and acknowledges Pause locally. The SessionOwner does not retain a transition queue for the composition root. The worker therefore has no safe point at which it can observe each Pause/Activate transition after the Session borrow is released and coordinate Display/Input participants before the next dispatch.

### Required event-loop contract

The coordinator integration needs a narrow owner-thread post-dispatch hook, or an equivalent explicit transition-wakeup source, with these properties:

1. It runs only after Calloop dispatch has returned and all event-source callbacks for that dispatch have completed.
2. It runs before the next event-loop dispatch, so a queued Pause prevents another ordinary dispatch cycle from proceeding unchecked.
3. It executes on the same worker thread as SessionOwner and DisplayDeviceOwner; no `Seat`, descriptor or owner crosses threads.
4. It can return a typed blocked/error outcome that stops normal dispatch while preserving the runtime, Session and participant owners for the already-defined recovery policy.
5. It does not run inside the libseat callback or while the mutable `AureaSession` borrow is held.
6. Existing `run_until` and teardown behavior remain compatible; the new hook must not force-close source registrations after a participant failure.

### Transition ownership

The Session readiness callback should be limited to dispatching libseat and publishing the resulting transitions into a SessionOwner-owned queue. The composition root drains that queue at the post-dispatch boundary. Pause is acknowledged only after all registered participants return successful, generation-matched quiescence outcomes and after the backend-specific protocol gate is satisfied. Activate is an observation that initiates a separately validated reactivation path; it is not permission to reuse prior Display resources.

The participant inventory must be explicit and generation-scoped. Display admission must register its participant before it can retain a SessionDevice token or DRM/GBM consumer. Future Input admission must obey the same rule. A participant cannot be omitted merely because it was created after SessionOwner registration.

### Scope of this step

This is a runtime/Session composition contract, not an implementation of pause/resume. It identifies the missing dispatch boundary that must be established before changing the current Session callback. No new acknowledgement, retry, resume-FD or owner-release behavior is authorized here. No code, build, test, formatting, CI, ISO or hardware validation was performed.


## 37. Compositor post-dispatch coordination hook

The native compositor runtime now exposes `run_until_with_post_dispatch_and_source_teardown()`. It preserves the existing source-teardown entry point as a compatibility wrapper with a no-op post-dispatch callback.

For each successful Calloop dispatch, the runtime first processes peer credentials, disconnected clients, window state, keyboard focus and clipboard state. It then invokes the owner-thread post-dispatch hook before starting another dispatch cycle. This gives the composition root a deterministic point to drain Session transitions after all Calloop callbacks have returned.

A post-dispatch coordination error returns immediately. It deliberately does not invoke the teardown hook and does not close the source registry or Wayland event sources. The runtime and registered sources remain available to the caller's recovery policy. This is distinct from an event-loop dispatch failure, for which the existing teardown hook behavior is preserved.

The new hook is infrastructure only. SessionOwner still needs a transition queue, and the composition root still needs a generation-scoped participant coordinator. Until those pieces are implemented, the current Session callback behavior has not been made safe for a live Display owner. In particular, this runtime API alone does not authorize Pause acknowledgement or device reactivation.

No build, test, formatting, CI, ISO or hardware validation was performed for this change.


## 38. SessionOwner transition queue

The Calloop Session source callback no longer invokes acknowledgement logic. It calls `collect_session_events()`, which dispatches libseat and returns the resulting `SessionEvent` values after the mutable Session borrow is released. The callback appends those values to a queue owned by `SessionOwner`.

`SessionOwner::take_pending_transitions()` is the composition-side drain operation. It is intended to be called from the runtime's post-dispatch hook, where all source callbacks for the cycle have completed. The queue is owner-thread-local (`Rc<RefCell<VecDeque<_>>>`) and carries only typed transitions; it does not transfer Session handles, descriptors or device ownership.

The previous empty-inventory acknowledgement path has been removed. No code in the new collection path calls `acknowledge_disable()`. This is intentionally fail-closed: a Pause transition remains pending in AureaSession until a later coordinator explicitly validates participant quiescence and the backend protocol. Activate is likewise only a queued observation and does not reactivate Display resources.

This step establishes collection and ownership, not complete Session coordination. The worker has not yet been changed to consume the queue; the next step is to implement the typed participant coordinator and connect its processing to the post-dispatch hook. Until then, a live Session transition must not be treated as safely coordinated. No build, test, formatting, CI, ISO or hardware validation was performed.


## 39. Generation-scoped Session participant inventory

A focused coordinator module now defines the owner-thread participant inventory in `components/aurea-desktop/src/composition/session/coordinator/participants.rs`.

Each record has a stable participant ID, a generation and a domain kind (Display or Input). The registry does not own descriptors, DRM objects, Input devices or domain runtimes. Those remain with their domain owners. Multiple participants of the same kind are permitted; for example, the model does not assume that one Display device or one Input endpoint represents the whole domain.

The state model distinguishes Active, Quiescing, Quiesced, Reactivating and Blocked. Quiescence and reactivation reports require an exact ID/generation key and the expected in-flight state. A stale report, a report in the wrong state, or a blocked outcome cannot be accepted as success. The registry validates that every record is Quiesced before a pause-completion decision, and advances generations before reactivation work begins.

This is deliberately a state and evidence registry, not a callback dispatcher. It does not call Display or Input, and it does not yet register the existing `DisplayDeviceOwner` from the worker. That integration must be performed by the composition root before device admission can be treated as coordinated. A participant must be registered before acquiring or retaining Session resources; a registration failure must abort admission and roll back the just-admitted resource.

No Pause acknowledgement is issued by this module. The backend-specific libseat protocol constraint documented earlier remains in force. No build, test, formatting, CI, ISO or hardware validation was performed.


## 40. Participant inventory rollback and generation preflight

The participant registry now preflights every next generation before mutating any record during reactivation. If one generation counter is exhausted, no participant generation or state is advanced; the operation cannot leave a partially reactivated inventory.

Two exact-key removal operations are also defined:

- `cancel_unadmitted(key)` is limited to an Active registration whose owner has not acquired Session-backed resources. It is the rollback path for a participant registration made before admission when admission itself fails.
- `retire_quiesced(key)` is limited to a generation-matched Quiesced participant. It is valid only after the domain owner has actually retired its Session-backed resources.

Neither operation closes a descriptor or calls libseat. The registry only validates lifecycle evidence and removes its metadata record. Display integration remains gated on a real participant-owned quiescence/reacquisition contract; current `DisplayDeviceOwner::shutdown()` is terminal teardown and must not be reused as a pause operation because it closes the Session registration rather than preserving a resumable participant.

No build, test, formatting, CI, ISO or hardware validation was performed.


## 41. Domain participant operation contract and coordinator

The Session coordinator now has two focused modules:

- `coordinator/participant.rs` defines the owner-thread `SessionParticipant` contract. The domain owner exposes its exact generation key and implements separate `quiesce` and `reactivate` operations. The owner retains all domain resources; the coordinator never takes ownership of them.
- `coordinator/coordination.rs` applies those operations to the participant inventory. It checks the owner's exact key against the registry key, reports typed outcomes, aggregates partial failures, and refuses to treat missing or mismatched owners as success.

The contract makes the resource boundary explicit. Quiesce must stop new work and reach a safe point without destroying resources needed by a supported resume path. Reactivate must reacquire or revalidate backend resources; an old descriptor is not valid merely because libseat emitted Enable. An operation error moves the corresponding inventory record to Blocked. A missing owner or generation mismatch also blocks the record rather than silently skipping it.

This coordinator is not yet wired into `worker_entry.rs`, and `DisplayDeviceOwner` does not yet implement the contract. That omission is intentional: its existing shutdown path is terminal and closes the Session device registration. A correct Display implementation needs a separate reversible quiescence lifecycle and a backend-supported reacquisition path. Until then, no Pause acknowledgement or resume claim is permitted.

No build, test, formatting, CI, ISO or hardware validation was performed.


## 42. Participant retry and unique-owner validation

The participant coordinator now treats an incomplete quiescence operation as a resumable in-progress cycle only while the registry record remains `Quiescing`. A later coordinator pass receives that same generation key again, so the domain operation must be idempotent. A participant already reported as `Quiesced` is not invoked again. A participant reported as `Blocked` is not silently retried or counted as quiesced.

For both quiescence and reactivation, the coordinator requires exactly one domain owner for each registry identity. Missing owners, duplicate owners, and generation mismatches produce a blocked outcome. This prevents a first-match lookup from selecting an arbitrary owner when composition wiring is incorrect.

This is still a coordinator contract and not a live Pause/Enable implementation. Display has no reversible Session participant implementation, and the worker remains deliberately unwired until Display can prove a safe pause and a real backend reacquisition path.


## 43. Partial reactivation retry semantics

Reactivation can partially succeed: one domain may reacquire its backend resources while another remains in progress. The participant registry therefore no longer requires every record to remain `Quiesced` before a retry. `begin_reactivation` accepts the mixed `Active` and `Reactivating` state set, leaves already-`Active` participants untouched, and returns only participants still `Reactivating`.

A `Quiesced` participant receives its next generation exactly once when first admitted to reactivation. A participant already `Reactivating` retains that same generation across retries. This prevents duplicate activation of successful participants and prevents a retry from invalidating an outstanding owner operation with a newly incremented generation. A `Blocked` record remains fail-closed and requires a separately designed explicit recovery path; it is not silently retried.

This change only defines inventory retry semantics. It does not claim that Display or Input can yet reacquire their backend resources, and it does not enable Session Pause/Enable handling in the worker.


## 44. Phase-scoped recovery from Blocked

A participant record now retains the operation phase that caused `Blocked`: `Quiesce` or `Reactivate`. The coordinator exposes an explicit `recover_blocked(registry, key, phase)` gate. It requires the exact participant identity and generation and rejects a recovery phase that differs from the recorded failure.

A successful recovery gate moves the record back to the corresponding in-progress state without changing its generation:

- `Quiesce` returns to `Quiescing`; the caller then retries `quiesce_all`.
- `Reactivate` returns to `Reactivating`; the caller then retries `reactivate_all`.

The retry must use the same domain owner and be idempotent. Recovery does not declare success, acknowledge Pause, fabricate a replacement descriptor, or erase the diagnostic history outside the participant's blocked record. It only authorizes another attempt of the exact failed phase. A different phase, stale key, missing owner, duplicate owner, or failed retry remains fail-closed.

No Display participant is registered yet. This recovery gate is coordinator infrastructure only; actual Display quiescence and Session backend reacquisition remain prerequisites for worker integration.


## 45. KMS paused-resource quiescence evidence

The KMS device lifecycle now exposes `validate_paused_resources_released()`. The method is valid only in the `Paused` phase and reports the exact outstanding resource classes and counts through the existing `ResourcesStillOwned` error. A successful result means the lifecycle's registered dependent-resource leases have all been released for that pause interval.

This is deliberately separate from `pause()`: pause prevents new resource acquisitions, while the new validation observes whether existing registered owners have drained. It does not release resources, close descriptors, acknowledge a Session transition, or prove that unregistered Display resources have been quiesced.

The current Display runtime still does not acquire or release these KMS lifecycle resource leases for its DRM event source, GBM manager, framebuffer guards, renderer, or KMS surfaces. Therefore this API is a KMS-side safety primitive, not yet end-to-end Display pause support. Wiring each lease to its true owner and release point remains required before Session worker integration.


## 46. Display-owned access to KMS resource accounting

Display now exposes narrow forwarding methods on `DisplayDeviceRuntime`: `acquire_device_resource`, `release_device_resource`, and `validate_paused_resources_released`. Acquisition is accepted only while the Display runtime is Active and the underlying KMS lifecycle is Open. Release updates accounting only; the caller must first have actually removed or dropped the concrete resource.

These methods establish one accounting boundary without moving ownership of DRM descriptors, event sources, GBM objects, framebuffers, renderers, or KMS surfaces into the lifecycle. They do not yet install leases in `DisplayDeviceOwner`. In particular, the current shutdown ordering and GBM/event-source construction paths still need owner-held lease state and failure-safe rollback before these forwarding methods can be used as end-to-end evidence. No pause/resume integration is claimed by this change.


## 47. Owner-held GBM and DRM event-source leases

The composition `DisplayDeviceOwner` now records lifecycle leases for the concrete GBM registration and DRM event source. The leases are admitted only after the corresponding GBM registration or Calloop source registration succeeds. The owner retains explicit booleans so a partially completed teardown can distinguish an outstanding lease from a completed release.

Teardown ordering is now:

1. Unregister the DRM event source and release its `EventNotifier` lease only after unregister succeeds.
2. Recover/cancel pending single-CRTC and multi-CRTC KMS routes.
3. Remove the concrete GBM registration and drop its manager.
4. Release the `GbmAllocator` lease only after concrete GBM removal succeeds.
5. Enter Display/KMS close only after those dependent leases have been released.
6. Drop the DRM descriptor, complete Display close, and return the original Session token.

A failed event-source unregister retains its lease and source ID. A failed GBM removal restores the manager in the owner and retains its lease. If GBM removal succeeds but lease release fails, the owner retains the pending lease flag so a later call retries the accounting release without attempting to recreate GBM.

This is the first concrete owner integration, not complete device quiescence. Framebuffer, KMS surface, and renderer owners still need their own leases and exact release points. The existing libseat/logind PauseDeviceComplete timing limitation remains unresolved; these leases do not authorize a Session acknowledgement or prove protocol-level pause safety.


## 48. Framebuffer guard lifecycle leases

Framebuffer lifecycle accounting is now attached to all three concrete registration boundaries in `DisplayDeviceRuntime`: single-guard registration, batch registration, and the coordinated published-resource commit. Each retained framebuffer guard has one `DrmDeviceResource::Framebuffer` lease. Admission happens before registry ownership changes; if validation or batch commit fails, the pre-admitted leases are rolled back while the original guards remain with the caller/staging recovery path.

Retirement remains gated by exact physical-target detach evidence and target generation. The registry validates the full requested ID set before removing a guard. A successful destroy advances the detached target's guard queue and creates an explicit lease-release obligation; the obligation is cleared only after the lifecycle accepts the release. If release fails, section 49 defines the retry path without attempting to destroy the absent guard again. A failed destroy restores the original guard and leaves both its registry record and lease intact. The close preflight already rejects non-empty framebuffer registries, while the KMS lifecycle independently rejects outstanding resource counts.

The lease count is therefore tied to retained guard ownership rather than merely to framebuffer IDs observed in a request. This change does not claim that every external or legacy caller has been removed; production publication uses the coordinated commit boundary, and callers must not bypass the runtime's registration APIs. No tests, builds, or hardware checks were run.


## 49. Retryable framebuffer lease release after irreversible destruction

Framebuffer retirement now distinguishes two progress points that cannot be rolled back together. Once the registry's destroy callback succeeds, the concrete guard is gone and the detached target's framebuffer-destruction queue advances immediately. The corresponding lifecycle lease is then released.

If lifecycle release fails after destruction, the target records a separate count of framebuffer leases pending release. A subsequent retirement call drains this count before attempting to destroy another guard. It therefore retries only the accounting operation and never asks the framebuffer registry to destroy a guard that no longer exists.

The target is marked `framebuffers_destroyed` only after both the framebuffer destruction queue and the pending lease-release count are empty. A failed destroy still leaves the original guard registered and does not advance either progress point. This preserves retry semantics across both failure boundaries without fabricating or restoring a destroyed guard.

The pending count is scoped to the exact detached physical target and is updated on the serialized Display owner thread. It is accounting recovery state, not permission to close the device while a lease remains outstanding. No build, test, formatting, CI, ISO or hardware validation was performed.


## 50. Atomic rollback of framebuffer lifecycle lease admission

Framebuffer registration and published-resource commit may acquire several lifecycle leases before ownership is transferred. If a later admission or registry validation fails, the acquired prefix must be rolled back without silently ignoring a release error.

The KMS lifecycle now exposes `release_many(resource, amount)`. It validates the complete owned count before changing it, then applies the decrement as one operation; it cannot partially release a requested batch. Display uses this operation for rollback of single registration, batch registration, and coordinated publication.

If the lifecycle count cannot satisfy the exact rollback, Display returns an explicit `LifecycleLeaseRollbackFailed` or `FramebufferLeaseRollback` failure instead of hiding the accounting fault behind the original admission/registry error. The framebuffer guards are still returned to the caller, and the coordinated publication staging remains retained by its commit error. The failure indicates an ownership-accounting invariant violation and must block treating the operation as cleanly rolled back.

This is an atomic count update within the serialized lifecycle owner, not a process-crash transaction. No build, test, formatting, CI, ISO or hardware validation was performed.

## 51. Framebuffer lease admission is registry-owned

The generic Display lifecycle forwarding methods may account for non-framebuffer dependent resources, but they reject `DrmDeviceResource::Framebuffer`. Framebuffer leases can be admitted and released only by the concrete guard-registration and retirement paths. This prevents a caller from incrementing or decrementing the framebuffer count without a corresponding retained or retired guard, preserving the intended one-lease-per-guard relationship. The lifecycle counter remains accounting evidence; it does not itself own the guard or prove that an external resource was destroyed.

## 52. Framebuffer lease consistency audit

Display exposes a read-only consistency check comparing the KMS lifecycle framebuffer lease count with the number of guards retained by the framebuffer registry plus the number of destroyed guards whose lease release remains pending in detached-target retirement state. A mismatch is surfaced as an explicit Display error rather than silently normalized. This check is accounting evidence only: it does not destroy resources, repair counters, or replace the ordered retirement protocol.

## 53. Session transition queue is not yet consumed by the worker

A fresh source trace of the current `main` branch found that
`SessionOwner::register()` dispatches libseat readiness and appends the
resulting `SessionEvent` values to `pending_transitions`. The owner exposes
`take_pending_transitions()`, but `run_native_compositor()` does not call
it. The post-dispatch hook currently processes DRM hotplug only. Consequently,
the current worker has no composition-side handling for either `Pause` or
`Activate`; collecting the event is not equivalent to coordinating the
transition.

The coordinator infrastructure under
`composition/session/coordinator/` provides generation-scoped participant
records and all-participant quiesce/reactivate operations, but the worker
does not yet register concrete Display/Input owners as participants or invoke
those operations. Do not treat the presence of the coordinator types as proof
of a live Session coordinator.

This gap must be resolved before claiming Session pause/resume support. The
next implementation must:
- consume transitions after libseat dispatch has returned and the Session
  RefCell borrow has ended;
- bind only concrete, live resource owners to participant records;
- make Display quiescence prove the exact safe state of DRM event sources,
  pending KMS work, GBM, framebuffer guards, mode blobs and Session device
  registrations;
- reacquire a fresh Session-granted descriptor and rebuild/revalidate
  dependent resources on Activate rather than reusing stale descriptors;
- preserve participant generations and exact retry state across partial
  failure.

There is an additional backend constraint: the AureaOS Live profile selects
libseat's logind backend. The backend-specific PauseDeviceComplete timing
described in section 10 means a post-dispatch consumer teardown cannot be
assumed to precede logind's pause completion. A worker queue consumer alone
does not solve that protocol constraint. The exact deployed libseat build and
backend behavior must be handled explicitly; do not claim that a later
`acknowledge_disable()` call gates logind's PauseDeviceComplete.

Until the protocol and concrete participant adapters are implemented, this
remains an explicit unsupported lifecycle path. Do not silently discard
Session transitions or acknowledge them as if participant quiescence had
been proven. No build, test, formatting, CI, ISO or hardware validation was
performed for this source review.
## 54. Exact Fedora 45 libseat logind callback ordering — 30 December 2026

The backend constraint was checked against the exact upstream seatd 0.9.3
source used by Fedora 45's published libseat-0.9.3-2.fc45 package, rather
than relying on the current upstream branch or on the Rust wrapper version.

In libseat/backend/logind.c at tag 0.9.3:

1. handle_pause_device() receives the logind PauseDevice signal.
2. For the graceful pause type, it calls set_active(session, false).
3. set_active() synchronously invokes the registered libseat
   disable_seat listener callback.
4. When that callback returns, handle_pause_device() immediately calls
   logind's PauseDeviceComplete method.
5. The backend's disable_seat() implementation itself is a no-op.

AureaOS's pinned Rust libseat = 0.2.4 listener callback currently only
sends SessionEvent::Pause through an MPSC channel. The worker consumes
that event, if wired, only after Seat::dispatch(0) returns. That is later
than the synchronous listener callback and therefore later than the
backend's PauseDeviceComplete call. Calling
AureaSession::acknowledge_disable() afterwards invokes the backend's
no-op disable_seat(); it cannot defer or retract the already-issued
logind completion.

The public libseat event abstraction also translates the listener callback
into only Pause or Activate. It does not expose the original PauseDevice
type (pause, force, gone) or its major/minor device identity to AureaOS.
Those distinctions must not be reconstructed from a generic seat transition.

This confirms a hard integration boundary for the current Live profile:
post-dispatch participant coordination cannot satisfy logind's
device-specific graceful-pause ordering when using this libseat backend.
The coordinator registry and Display resource leases remain useful
primitives, but they do not solve the backend protocol. Do not wire a
post-dispatch Pause handler that claims to quiesce before
PauseDeviceComplete, and do not treat acknowledge_disable() as that gate.

Before implementing production Pause/Activate, the platform contract must
choose and document a backend interface that exposes the required pause
identity and completion control, or another supported session/device
revocation protocol with equivalent guarantees. Any replacement must
preserve the single Session authority and Rust-native ownership model; it
must not silently open DRM nodes outside Session or add an unreviewed
language bridge. The exact backend choice and its failure semantics are
still unresolved.

Sources reviewed:
- Fedora 45 package metadata: libseat-0.9.3-2.fc45, version 0.9.3.
- Upstream source tag: seatd/libseat/backend/logind.c, tag 0.9.3,
  functions handle_pause_device, set_active, and disable_seat.
- AureaOS: aurea-session/src/session.rs,
  composition/session/owner.rs, and composition/worker_entry.rs.

No source code was changed. No build, test, formatting, CI, ISO or hardware
validation was performed.
## 55. Session backend ownership decision — no parallel logind controller

Source review confirms that the workspace already locks zbus 5.19.0 and
uses it in several Rust platform adapters. This makes a Rust-native logind
implementation technically plausible without introducing a C/C++ bridge.
It does not make it safe to add a second logind controller beside libseat.

The current AureaSession directly owns libseat::Seat and its Device
registrations. The selected Live profile sets LIBSEAT_BACKEND=logind, so
libseat already owns the logind session control path and device TakeDevice
and ReleaseDevice operations. A parallel zbus connection that independently
calls TakeControl, TakeDevice or ReleaseDevice would create overlapping
authorities and ambiguous descriptor/registration lifetimes. Do not add
such a parallel path.

Any Rust-native replacement must be a backend substitution behind the
single AureaSession authority, not a sidecar. The backend boundary must
own, as one coherent unit:
- seat acquisition and release, including session identity and seat name;
- readiness/dispatch and typed lifecycle notifications;
- device admission and release, returning owned descriptors plus opaque
  backend registration handles;
- device-specific graceful pause completion, preserving major/minor
  identity and the pause cause (pause, force, gone);
- active/inactive state and fresh device admission after reactivation;
- failure semantics that retain unresolved registrations and never
  fabricate successful release.

The composition-facing API must not expose raw D-Bus connections, logind
object paths, or backend registration handles. It should expose typed
session/device capabilities and typed transitions. Display and Input must
continue to acquire devices only through AureaSession.

Implementation must also establish how logind PauseDevice signals are
correlated with the exact device registrations already owned by AureaOS,
how duplicate or out-of-order signals are handled, and how the event loop
can finish the required PauseDeviceComplete operation without blocking or
re-entering a mutable AureaSession borrow. A generic Pause/Activate event
alone is insufficient. The backend must not report graceful pause complete
until the relevant device consumers have reached the backend-defined safe
point; force and gone must remain distinct and must not be treated as a
graceful acknowledgement request.

Recommended implementation sequence:
1. Define the private backend contract and typed event/device-registration
   records inside aurea-session without changing the public AureaSession
   API or the current libseat behavior.
2. Move the current libseat implementation behind that contract and
   explicitly mark its generic Pause/Activate path as lacking
   device-specific graceful-pause completion control.
3. Implement a separate Rust logind backend behind the same contract,
   using the existing zbus dependency only after verifying the exact
   logind D-Bus protocol, signal ordering, session identity and error
   recovery semantics.
4. Make the Live profile select exactly one backend and remove the
   parallel libseat control path for that profile.
5. Only then connect concrete Display/Input participant quiescence and
   resume to the backend's typed device-pause lifecycle.

No dependency or source code was changed in this decision. In particular,
zbus was not added to aurea-session, and libseat was not removed. This
avoids a half-migration in which two components control the same logind
session. No build, test, formatting, CI, ISO or hardware validation was
performed.
## 56. logind device signal contract and descriptor replacement — 30 December 2026

The systemd-logind D-Bus contract adds two requirements to the backend
replacement described in section 55:

- TakeControl is exclusive per D-Bus connection for a session. A second
  controller is rejected unless it uses the privileged force path, which
  AureaOS must not use to displace another session manager.
- PauseDevice and ResumeDevice are delivered exclusively to the active
  controller for devices admitted through TakeDevice. Both carry the
  character-device major/minor identity.
- PauseDevice("pause") is a synchronous handshake: the controller must
  quiesce that exact device and call PauseDeviceComplete(major, minor).
  logind may force completion if the controller does not respond in time.
- PauseDevice("force") is already revoked and is notification only;
  it must not be handled as though a graceful pause window remains.
- PauseDevice("gone") means the device was unplugged; no ReleaseDevice
  call is required for that registration.
- ResumeDevice supplies a new file descriptor. The consumer must switch
  to the new descriptor and close the old one; the descriptors are not
  guaranteed to refer to the same underlying kernel open-file description.
- Active property changes are not a replacement for device-specific events.
  PauseDevice precedes the Active property change; ResumeDevice precedes
  the corresponding active-state update. A device can remain paused even
  while the session is Active.

These rules mean that AureaSession's current SessionDevice token model
cannot simply keep the original descriptor across Activate. The backend
must be able to replace the descriptor while preserving the logical
registration identity, increment a device-access generation, and notify
the owning domain to replace its descriptor duplicate and rebuild
descriptor-derived state. A ResumeDevice descriptor must be validated
against the expected device identity before it is published to consumers.

The backend event queue must preserve ordering and exact device identity.
It must not coalesce PauseDevice and ResumeDevice by session-wide boolean,
nor infer a ResumeDevice from Active=true. It must also retain pending
PauseDeviceComplete work across a failed D-Bus call without falsely marking
the device quiesced. Device removal (gone) and forced revocation (force)
must invalidate the current descriptor generation even when graceful
resource retirement could not finish.

Source: systemd-logind D-Bus interface documentation, methods TakeControl,
TakeDevice, ReleaseDevice and PauseDeviceComplete, plus PauseDevice and
ResumeDevice signal contracts. The current systemd interface documentation
explicitly states exclusive controller ownership, the synchronous pause
handshake, forced/gone semantics and replacement descriptor delivery.

No source code or dependencies were changed in this review. No build, test,
formatting, CI, ISO or hardware validation was performed.

## 57. SessionDevice has stable registration identity but no descriptor generation — 30 December 2026

The current `aurea-session` source defines `SessionDeviceId` as a stable registration identifier and `SessionDevice` as an owned duplicate of the descriptor returned when the registration is opened. `SessionDevice` exposes borrowed access and `try_clone_fd()`, but it has no descriptor-generation field, replacement operation, or event that publishes a replacement descriptor.

The current consumers rely on this fixed-descriptor model:

- Desktop Display duplicates the descriptor while constructing its DRM device owner and retains the original `SessionDevice` token for coordinated close.
- Linux Input duplicates the descriptor for libinput and retains its Session registration token until the close callback returns it to Aurea Session.

This model is adequate only for the existing open/close lifecycle. It does not represent logind `ResumeDevice`, which supplies a new descriptor for the device. A stable registration ID must not be interpreted as proof that an old descriptor remains valid or that existing duplicates have been refreshed.

The replacement contract must distinguish at least:

1. **Registration identity** — stable identity of the logical device admission within one Aurea Session instance.
2. **Descriptor generation** — monotonically advancing identity for each descriptor instance accepted for that registration.
3. **Descriptor replacement** — a newly received descriptor becomes the current descriptor only after validation; prior-generation consumers are invalidated and must stop using their duplicates.
4. **Consumer recovery** — Display, Input and any other device owner must explicitly release prior-generation state, obtain access to the new descriptor, and independently revalidate their device-specific state before reporting availability.
5. **Close ownership** — the original backend registration remains owned by Aurea Session and is closed through its backend-specific lifecycle; descriptor replacement must not silently create a second logical registration or lose the close capability.

Do not mutate a shared descriptor in place and assume existing `OwnedFd` duplicates follow it: duplicated descriptors refer to the same open file description, and a newly supplied ResumeDevice descriptor is a new descriptor instance. Do not make `SessionDeviceId` itself generation-scoped; that would conflate logical registration identity with descriptor incarnation.

No descriptor-generation API is implemented yet. Do not wire ResumeDevice recovery or claim that the current SessionDevice token supports it. The next implementation design must define how the owner-thread Session authority delivers replacement descriptors to consumers without transferring backend ownership or allowing stale generations to continue operating.

No source, dependency or runtime change was made. No build, test, CI, ISO or hardware validation was performed.
