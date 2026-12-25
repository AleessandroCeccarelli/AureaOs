<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Desktop Composition — Normal Shutdown

**Status:** source-backed inventory and architectural constraints. This document distinguishes the current Shell shutdown path from the required shutdown contract for the future native composition. It does not introduce APIs or claim that AURORA Runtime or Aurea Session is integrated into the production desktop.

## 1. Scope

This document covers orderly shutdown after the desktop has reached its operational state. It is not the startup-failure rollback described in [Desktop Composition — Startup Failure and Rollback](23-DESKTOP-COMPOSITION-STARTUP-ROLLBACK.md), nor the temporary libseat Disable transition described in documents 18 and 20.

A normal shutdown is a coordinated ownership release: stop accepting new work, stop consumers, release their resources, then release the platform resources on which they depend. A seat Disable acknowledgement is a different protocol and must not be used as a synonym for application shutdown.

The reviewed production desktop path still does not construct `AuroraRuntime` or call `AureaSession::open()`. Current Shell behavior and future composition requirements are therefore documented separately.

## 2. Current Shell shutdown path

The reviewed sources are `Aurea-Shell/aurea-shell/src/app.rs`, `app/compositor_worker.rs`, `runtime/lifecycle.rs`, `session.rs` and `state.rs`.

### 2.1 Shutdown request and Shell event loop

- The shutdown handler publishes `ShellEvent::ShutdownRequested` to the Shell event bus.
- The compositor worker also publishes the shutdown event when compositor dispatch returns or panics.
- Shell dispatch maps the shutdown event to `ShellRuntime::stop()`.
- If the event receiver disconnects, the Shell event loop also calls `stop()`.

### 2.2 Shell UI lifecycle

The current `ShellRuntime::stop()`:

1. Moves the Shell `DesktopSession` from Active or Locked through Stopping to Stopped.
2. Clears pending text insertion and clipboard-history paste responses.
3. Clears pending permission-consent requests and removes their presentation/adapter references so unanswered requests are cancelled rather than approved.
4. Stops the Shell lifecycle state.

The Shell `DesktopSession` is a UI lifecycle tracker. This operation does not close libseat, stop an AURORA Runtime, or release a platform session.

### 2.3 Input-method client and compositor worker

After the Shell event loop returns, `app.rs`:

1. Stops the private input-method client.
2. Requests compositor shutdown through the shared `ShutdownSignal`.
3. Joins the compositor worker.
4. Returns the Shell event-loop result first, then the compositor result if the former succeeded.

The worker owns the compositor instance on its thread. It runs compositor dispatch until termination and then returns, allowing the instance to be dropped on its owning thread. The join is the Shell-side synchronization point before the caller proceeds.

This is the current legacy Shell/compositor arrangement. It must not be assumed to define the future compositor's thread topology after reconstruction.

## 3. Current AURORA Runtime shutdown contract

The current `aurea-runtime` crate is not called by the reviewed desktop startup path. Its independent `stop_all()` implementation:

- traverses the successful startup order in reverse;
- invokes `stop()` only for services currently in Ready state;
- attempts the remaining eligible services even if one stop fails;
- marks successful services Stopped and failed services Failed;
- seals the runtime, clears the startup order and returns an aggregate shutdown error when needed.

This is dependency-ordered service shutdown, not platform-session shutdown. It does not close Aurea Session, remove an external event source, join the compositor worker or stop Shell presentation. Those resources remain owned by their respective owners.

## 4. Current Aurea Session release contract

The current `AureaSession` owns the libseat `Seat` and the original libseat device registrations. Device consumers receive duplicated owned descriptors through `open_device()`.

The session source provides:

- `close_device()` to drop a consumer-facing `SessionDevice` and close its matching libseat registration;
- `close_all_devices()` to attempt every remaining registration and return the first close error;
- `Drop` as a best-effort fallback for registrations still present.

The documented precondition for `close_all_devices()` is that consumers have already stopped and dropped their duplicated descriptors. `Drop` does not prove that consumers were quiesced or that explicit close operations succeeded.

The current session type does not expose a separate explicit `close()` method in the reviewed source. The future owner must therefore define how event-source removal, device-registration closure and final Seat destruction are sequenced without inventing a second owner.

## 5. Required future composition shutdown sequence

The distinction between consumer descriptor release, successful libseat close, uncertain close outcomes and final Drop fallback is governed by [Session Device Release, Revocation and Partial-Failure Contract](27-SESSION-DEVICE-RELEASE-REVOCATION-FAILURE.md). Drop remains best-effort and cannot be reported as verified clean shutdown.



The future composition root must coordinate the following responsibilities while preserving each resource's owner:

1. **Stop admission.** Prevent new desktop operations, service requests and new session-device opens from entering the shutdown graph.
2. **Stop presentation-facing activity.** Shell stops accepting new user interactions and resolves or cancels pending requests according to each request's ownership contract.
3. **Stop dependent clients and consumers.** Stop clients such as input-method integration before the compositor/display resources they use. Stop domain consumers before their providers.
4. **Stop AURORA services.** Stop registered services in reverse dependency order. Each service releases the resources it owns and reports failures through its lifecycle result.
5. **Quiesce platform device consumers.** Ensure Input, Display/KMS and any session-managed peripheral provider have stopped I/O and dropped duplicated descriptors. Only components that actually own session-managed devices participate.
6. **Close session device registrations.** The single Aurea Session owner closes the remaining libseat registrations after consumers release their duplicates.
7. **Remove platform event sources.** Remove the libseat and other platform sources from the event loop only when no remaining consumer requires their dispatch.
8. **Release the session and event-loop resources.** Destroy the authoritative Aurea Session on its owner thread and then release the event-loop infrastructure according to its actual ownership.
9. **Join owned workers.** Join each worker before releasing resources it may still access. The exact placement of joins relative to service stops depends on the final thread and ownership graph.

This is a set of ordering constraints, not a fully selected total order. Independent services may be stopped according to their dependency graph. The final relationship between Shell, compositor, platform event loop and AURORA Runtime must be settled after the compositor reconstruction establishes the actual owners.

## 6. Failure handling during normal shutdown

Normal shutdown must not turn a cleanup failure into a false success:

- Attempt independent cleanup actions even when an earlier action fails.
- Preserve the identity of the owner and resource associated with each failure.
- Do not close Aurea Session while a consumer may still use a duplicated descriptor.
- Do not destroy an event loop while a registered source or worker still requires it.
- Do not retry a failed stop blindly unless that service's contract explicitly defines retry safety.
- Do not report the desktop as fully stopped while an owned worker may still be running or a required resource remains in an uncertain state.

AURORA Runtime already attempts all eligible Ready services during `stop_all()`, but it records failures and clears its startup order. It does not itself coordinate retries or platform resources. Composition-level reporting and recovery after partial shutdown remain open decisions.

## 7. Distinguish shutdown from session Disable

A libseat Disable event is a temporary loss of seat access, not a request to terminate the desktop. It requires the bounded participant quiescence and acknowledgement contract in documents 18 and 20.

Normal shutdown is terminal for the current desktop composition: stop services, release device registrations, remove event sources and destroy the session. Do not call `Seat::disable()` as a substitute for this sequence, and do not treat Shell UI lock/unlock as a seat transition.

## 8. Decisions intentionally left open

This document does not choose:

- the future composition-root type or module layout;
- the final thread topology and event-loop owner;
- exact Shell/compositor shutdown handshake after compositor reconstruction;
- whether any specific service is required or optional at shutdown;
- a new service stop API, global supervisor or cross-service event bus;
- retry policy or a numeric shutdown deadline without a verified owner-specific contract.

Those decisions require the concrete service and thread boundaries. Keep the implementation modular and define each owner's cleanup contract before integrating it into the composition.

## 9. Related contracts

- [Desktop Composition — Current Ownership Map](21-DESKTOP-COMPOSITION-OWNERSHIP-MAP.md)
- [Desktop Composition — Startup Sequence](22-DESKTOP-COMPOSITION-STARTUP-SEQUENCE.md)
- [Desktop Composition — Startup Failure and Rollback](23-DESKTOP-COMPOSITION-STARTUP-ROLLBACK.md)
- [Desktop Composition Root and Session Ownership](17-DESKTOP-COMPOSITION-SESSION-OWNERSHIP.md)
- [Session Coordinator — Dispatch and Failure Policy](20-SESSION-COORDINATOR-DISPATCH-AND-FAILURE-POLICY.md)
- [Session Coordinator — Desktop Integration Boundary](25-SESSION-COORDINATOR-DESKTOP-INTEGRATION.md)

No code, API, test, build, CI, ISO or hardware change is authorized by this document.
