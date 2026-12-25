<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Desktop Composition — Startup Failure and Rollback

**Status:** source-backed inventory and architectural constraints. This document records current Shell and AURORA Runtime behavior and defines rollback principles for the future composition. It does not introduce APIs or claim that AURORA Runtime or Aurea Session is integrated into the production desktop.

## 1. Scope

This document covers failures during startup and cleanup of resources acquired before desktop readiness. It is separate from the successful startup sequence in [Desktop Composition — Startup Sequence](22-DESKTOP-COMPOSITION-STARTUP-SEQUENCE.md) and from normal shutdown.

The current desktop entry point still invokes the existing Shell path. The reviewed source does not construct `AuroraRuntime` or call `AureaSession::open()`. Therefore, current Shell cleanup and the future composition-root requirements must remain distinct.

## 2. Rollback principles

1. **Do not release what was never acquired.** A failed construction step has no resource to clean up unless the constructor explicitly transferred partial ownership or documents its own rollback.
2. **The owner releases its resource.** Shell joins its compositor worker; the compositor worker drops its compositor; AURORA Runtime stops its registered services; the session owner closes libseat device registrations.
3. **Release in reverse dependency order.** Stop consumers before providers and release duplicated descriptors before closing the session registration that backs them.
4. **Attempt independent cleanup even after one cleanup error.** Preserve and report all cleanup failures where the owning contract supports it; do not silently treat best-effort cleanup as success.
5. **Do not clean up the same resource twice.** Ownership transfer and the point at which an owner relinquishes responsibility must be explicit.
6. **Keep the original startup failure distinguishable from rollback failures.** Cleanup errors must not erase the reason startup failed.
7. **Never claim rollback succeeded merely because a thread was joined or an object was dropped.** The relevant owner must report the result of its cleanup contract.

These are architectural requirements, not a new universal rollback manager.

## 3. Current Shell startup failure paths

The following observations describe the reviewed `Aurea-Shell/aurea-shell/src/app.rs`, `app/compositor_worker.rs`, `app/readiness.rs`, `app/shutdown.rs` and `runtime/lifecycle.rs`.

| Failure point | Current source behavior | Boundary / caveat |
|---|---|---|
| Compositor factory creation fails | Worker returns the factory error before readiness; readiness receiver closes and `await_compositor_ready` joins the worker. | The worker owns construction; no compositor dispatch has started. |
| Capability transfer or readiness notification fails | Worker returns an error; if readiness was not received, readiness handling joins it. | A constructed compositor is dropped on the worker as the function unwinds/returns. |
| Worker exits before readiness | Readiness helper joins it and maps the worker result to a Shell error. | No detached worker remains on this path. |
| Capability receiver closes after readiness | Shell requests shutdown, drops the start sender, joins the worker and returns an initialization error. | Worker is still waiting for the start signal; dropping the sender releases that wait. |
| `ShellRuntime::start()` fails | Shell drops the start sender and joins the compositor worker. | The compositor has not received the dispatch start signal. `ShellRuntime::start()` calls its lifecycle start, then session activation; if activation fails it calls lifecycle stop before returning. This is Shell lifecycle behavior, not AURORA Runtime rollback. |
| Shutdown-handler registration fails | Shell calls `runtime.stop()`, drops the start sender and joins the worker. | Cleanup errors are propagated before the initialization error, so the original cause can be obscured. |
| Compositor start-signal send fails | Shell calls `runtime.stop()`, requests shutdown, drops the sender and joins the worker. | Runtime and worker cleanup are both attempted; returned cleanup errors can take precedence over the startup error. |
| Trusted input-method connection is absent after dispatch starts | Shell attempts `runtime.stop()`, requests compositor shutdown and joins the worker. | The runtime stop error is deliberately ignored on this branch; compositor join error is propagated. |
| Input-method client creation fails | Shell attempts `runtime.stop()`, requests compositor shutdown and joins the worker. | The runtime stop error is ignored; compositor join error may supersede the client creation error. |
| Shell event loop exits | Shell stops the input-method client, requests compositor shutdown and joins the worker. | The event-loop result is returned before the compositor result if it is an error. |

The table is an inventory, not an endorsement that every branch preserves the primary failure and every cleanup failure equally. In particular, the capability-handoff failure branch requests shutdown before joining, while other pre-dispatch branches rely on dropping the start sender to release the worker blocked on its start receiver.

## 4. Current AURORA Runtime rollback behavior

The current `aurea-runtime` implementation is independent of the reviewed desktop startup path.

When `AuroraRuntime::start_all()` starts registered services:

1. It validates that services are in the Registered state and calculates dependency order.
2. It calls each service's `start()` in dependency order.
3. If a service start fails, it marks that service Failed and calls `stop()` on that failing service.
4. It then stops previously completed services in reverse order.
5. It records cleanup failures in `RuntimeError::StartFailed` and seals the runtime.

A failed service's own `stop()` is attempted even though its `start()` returned an error. The service contract must therefore define what `stop()` means after partial initialization and make it safe for that state. The runtime cannot infer which internal resources were acquired.

The separate `stop_all()` path attempts to stop every Ready service in reverse startup order, records failures, seals the runtime and clears its startup order. It does not retry services already marked Failed by a prior rollback.

These behaviors are current implementation facts. They do not prove that the runtime is composed into the desktop or that platform resources outside registered services are rolled back by it.

## 5. Aurea Session resource ownership

The current `AureaSession` owns libseat device registrations in its internal device map. `open_device()` returns a duplicated owned descriptor while retaining the original libseat `Device` registration.

The source provides two cleanup paths:

- `close_device()` drops the consumer-facing `SessionDevice` and closes the matching libseat registration.
- `close_all_devices()` takes all registrations and attempts to close each one, returning the first error after attempting all.
- `Drop` also attempts to close remaining registrations and logs failures.

The documented caller contract for `close_all_devices()` requires consumers to stop first and drop duplicated descriptors before registrations are closed. `Drop` is best-effort fallback, not proof of orderly consumer quiescence.

The reviewed desktop entry point does not currently open this session. Its cleanup must not be inserted into the existing Shell rollback description as though it already runs there.

## 6. Future composition-root rollback requirements

When the native composition is implemented, rollback must follow the actual ownership and dependency graph established by the approved composition design:

1. Stop admitting new work to components whose startup did not complete.
2. Stop only consumers that were successfully constructed/started or that explicitly own partial-construction cleanup.
3. For each partially started service, invoke its documented partial-start cleanup exactly once.
4. Roll back successfully started AURORA services in reverse dependency order.
5. Stop platform consumers and release their duplicated session-device descriptors.
6. Close remaining libseat device registrations through the single Aurea Session owner.
7. Remove platform event sources and release the session/event-loop resources in the order defined by their owner.
8. Join worker threads before releasing resources they may still access.

The exact ordering between Shell, compositor, platform event loop and AURORA Runtime cannot be finalized until the reconstructed compositor and the production composition root establish their real ownership and thread boundaries. Do not copy the current legacy worker order into the future architecture automatically.

## 7. Failure reporting and unresolved decisions

Rollback of session-managed device acquisition must preserve each registration's close outcome. In particular, a failed open-time descriptor duplication can also have a failed libseat close rollback; that registration must not disappear from ownership accounting. See [Session Device Release, Revocation and Partial-Failure Contract](27-SESSION-DEVICE-RELEASE-REVOCATION-FAILURE.md).



The future composition must preserve at least:

- the primary startup stage and cause;
- which resources were successfully acquired;
- which cleanup actions were attempted;
- which cleanup actions failed;
- whether any owner or worker may still be using a resource;
- whether the system reached a safe terminal failure state.

Still unresolved: the composition-level error representation, how partial construction reports owned resources, how cleanup failures are aggregated, and how the event-loop owner is joined or terminated after a failed startup. These require concrete owner boundaries; this document does not prescribe Rust types, traits, channels or state enums.

## 8. Related contracts

- [Desktop Composition — Current Ownership Map](21-DESKTOP-COMPOSITION-OWNERSHIP-MAP.md)
- [Desktop Composition — Startup Sequence](22-DESKTOP-COMPOSITION-STARTUP-SEQUENCE.md)
- [Desktop Composition — Normal Shutdown](24-DESKTOP-COMPOSITION-NORMAL-SHUTDOWN.md)
- [Desktop Composition Root and Session Ownership](17-DESKTOP-COMPOSITION-SESSION-OWNERSHIP.md)
- [Session Coordinator — Dispatch and Failure Policy](20-SESSION-COORDINATOR-DISPATCH-AND-FAILURE-POLICY.md)

No code, API, test, build, CI, ISO or hardware change is authorized by this document.
