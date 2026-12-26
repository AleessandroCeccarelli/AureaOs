<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Session — Device Release, Revocation and Partial-Failure Contract

**Status:** architecture contract for device release and session revocation. It records current source behavior and defines target safety semantics. It does not define Rust APIs or authorize implementation. No code, build, test, CI, ISO or hardware validation was performed or authorized.

## 1. Purpose

This contract closes the lifecycle gap between device acquisition (document 26), consumer teardown, libseat registration closure and forced session revocation.

The governing rule is:

**A resource is released only when its owner can prove that the consumer descriptor is no longer usable and the corresponding libseat registration has reached a known terminal outcome.**

A failed close, a dropped token, a removed map entry or a log message is not proof of release.

## 2. Current source behavior on main

The reviewed implementation currently behaves as follows:

1. `AureaSession::close_device()` extracts the registration ID and drops the supplied `SessionDevice` before calling `seat.close_device()`. The registration record is removed while the close is attempted; if libseat returns an error, the map retains a `CloseFailed` marker for that ID. The consumed `libseat::Device` handle is not retained and is not retried.
2. `AureaSession::close_all_devices()` takes the current registration map for iteration, attempts every still-open registration, and reinserts a `CloseFailed` marker for each failed close. Previously unresolved markers remain recorded and are reported again; they are not treated as successfully released.
3. `AureaSession::Drop` attempts to close whatever registrations remain and writes failures to stderr. Drop cannot return a structured result to the composition root.
4. During descriptor duplication failure in `open_device()`, the code attempts to close the newly opened libseat device. If both duplication and rollback fail, both errors are combined into the returned diagnostic and a `CloseFailed` marker is retained in the session map.
5. The Input adapter drops libinput's descriptor before trying to borrow AureaSession and close the associated SessionDevice. If the borrow fails, it removes the now-closed raw-FD mapping and retains the SessionDevice in a separate pending-close collection; it never reinserts the token under a raw FD that may be reused. Before admitting another device open, the adapter attempts to flush pending closes on the owner thread. If the adapter is destroyed first, it reports the outstanding count; AureaSession still owns the original registrations and must account for them during explicit owner-thread cleanup. This preserves the token until the adapter's deferred path or session-wide cleanup takes responsibility, but it does not yet expose a structured per-device result to the composition coordinator.
6. The Disable callback no longer acknowledges inside the callback: it queues Pause, and `AureaSession::acknowledge_disable()` is an explicit post-dispatch operation. The composition-owned coordinator and participant outcome path are not implemented yet, so the repository does not yet guarantee that every consumer is quiesced before acknowledgement.

These are source observations, not claims that a close failure has occurred on hardware. The current implementation now preserves an unresolved marker when libseat consumes a registration handle but reports a close error; this prevents the owner from silently claiming that the registration was released. It does not provide a retry handle or prove backend cleanup.

## 3. Resource states and proof of release

The architecture must distinguish the following conceptual outcomes for each session-managed registration:

| State | Meaning | Safe to report released? |
|---|---|---|
| Acquired | Session registration and consumer descriptor are live | No |
| Quiescing | Owner has stopped admission and is stopping device use | No |
| ConsumerReleased | All consumer-owned descriptor duplicates and dependent I/O are gone | Not yet |
| ClosePending | Session owner is attempting to close the libseat registration | No |
| Released | Consumer resources are gone and libseat close completed successfully | Yes |
| CloseFailed | libseat close returned an error; outcome/retry safety is not established | No |
| RevokedExternally | libseat/backend forcibly revoked access; local descriptor state may still exist | No, not by itself |
| Unknown | Ownership or close outcome cannot be proven | No |

These are semantic states, not proposed enum variants or a requirement to add a state field to every existing type.

A descriptor reaching EOF, becoming unusable, or being closed by one owner does not prove that every duplicate has been dropped. Similarly, dropping the SessionDevice token does not close the original libseat registration unless the matching close operation is completed.

The composition root must distinguish:
- consumer descriptor release;
- libseat registration close result;
- session-wide Disable/revocation acknowledgement;
- final destruction of the session owner.

Do not collapse them into one boolean such as `closed`.

## 4. Normal close protocol

For one device, the required semantic order is:

1. Stop new operations and new descriptor duplication for the affected consumer.
2. Quiesce in-flight I/O using the domain's bounded teardown policy.
3. Destroy or detach the provider/context that owns the descriptor.
4. Drop every descriptor duplicate owned by that consumer and its subordinate objects.
5. Return the matching registration token to the Aurea Session owner.
6. Attempt the libseat registration close on the Seat owner thread.
7. Record the explicit close outcome before reporting the device fully released.
8. Remove participant/resource tracking only after the outcome is known and the owner has no remaining resource responsibility.

The domain consumer owns steps 1–5. Aurea Session owns step 6 and the registration result. The composition/session coordinator observes and coordinates the overall transition; it must not close descriptors behind a live consumer.

A domain may report its I/O quiesced before the libseat close completes, but the coordinator must not treat that as full registration release. The distinction is important for Disable acknowledgement and shutdown.

## 5. Close failure and retry safety

A libseat close error must be treated as an uncertain terminal operation unless the selected libseat API/backend contract explicitly establishes otherwise.

Required rules:

- Do not silently remove the only record of a registration before its close outcome is known.
- Do not assume a failed close can be retried with the same `Device`; the call may consume ownership or partially perform the backend operation.
- Do not retry by reopening the path. That creates a new registration and does not resolve the old one.
- Do not mark the device Released merely because the consumer descriptor was dropped.
- Preserve the original close error and the identity of the affected registration in private diagnostics and composition-level failure reporting.
- If the API consumes the registration even on error, record that the local handle is no longer available and classify the outcome as uncertain; do not fabricate a retry handle.
- If the API contract proves the registration remains valid after a particular failure, any retry policy must be explicit, bounded and specific to that verified failure.
- Independent registrations should still receive their cleanup attempt where safe; one failure must not silently skip unrelated cleanup.
- A failed close leaves the session/composition in a degraded or Failed cleanup state. New opens must remain blocked wherever ownership cannot be proven safe.

No universal retry loop, timeout or recovery API is selected by this document.

## 6. Partial failure during multi-device cleanup

A session may own multiple registrations. Cleanup must preserve an outcome for each registration rather than reducing the result to only the first error.

The semantic result of a cleanup pass must distinguish:
- registrations closed successfully;
- registrations whose close returned an error;
- registrations not attempted because the owner could not safely proceed;
- registrations whose consumer still has a live or uncertain duplicate;
- registrations forcibly revoked by the backend;
- registrations whose state is unknown.

The owner should attempt independent safe closes and retain a complete failure report. It must not clear all ownership records before those outcomes have been recorded.

If some devices close and others fail:
- successfully released registrations remain Released;
- failed or uncertain registrations remain visible to the owner as unresolved;
- the participant does not report complete quiescence if it still owns an unresolved session resource;
- the coordinator follows the fail-closed policy in document 20;
- shutdown continues independent cleanup but must not claim complete resource release.

The exact data structure and public error type remain undecided.

## 7. Descriptor duplication and token misuse

The SessionDevice token and its descriptor are related but are not interchangeable.

Required ownership invariants:

- Every descriptor duplicate has one explicit owner.
- The owner closes its duplicate before returning the SessionDevice registration.
- A token must not be discarded while a consumer duplicate remains live.
- Moving the original descriptor out of a token does not close the libseat registration.
- A raw file descriptor number is never a stable registration key; descriptor numbers may be reused.
- SessionDeviceId is a local registration identity only, not a physical device or domain endpoint identity.
- A duplicate created for a consumer must be tracked until its close path has completed.
- Unknown or duplicate close callbacks must be reported as ownership inconsistencies, not silently treated as success.

The Input adapter still uses the raw descriptor number only as a temporary lookup key while the descriptor is live. On close, it removes that key after dropping the descriptor. If the session borrow is unavailable, the registration token moves to a separate pending-close collection; it is never reinserted under a descriptor number that the kernel may immediately reuse. Pending closes are retried before a subsequent device open. If no later open occurs, the adapter's destruction reports the outstanding count and the session owner remains responsible for closing its retained registrations during explicit cleanup.

### Public `into_fd()` ownership hazard

The current `SessionDevice::into_fd(self)` consumes the token and returns only its `OwnedFd`. The caller consequently loses the `SessionDeviceId` required by `AureaSession::close_device()`. No call sites were found in the repository; only the method definition exists.

Until the API is reviewed, consumers must not use this method for session-managed devices. Any future replacement must preserve a return path for the registration identity and make descriptor ownership explicit. This is an API review item, not an instruction to add a new wrapper or token type now.

### Session-affinity hazard

The current `SessionDeviceId` contains only a numeric ID allocated locally by each `AureaSession`; every new session starts its counter at the same initial value. `SessionDevice` carries no identity for the session instance that created it. `AureaSession::close_device()` accepts the token, drops it, and removes the local registration with the same numeric ID.

Consequently, passing a token from session A to session B can drop A's consumer descriptor and, if B has a registration with the same numeric ID, close B's unrelated libseat registration. A's original registration remains open. This is a source-confirmed cross-session ownership hazard, even though the intended composition uses one authoritative session.

The implementation now binds each SessionDevice to its creating AureaSession using a private, shared Rc identity token. AureaSession::close_device() checks pointer identity before reading the numeric registration ID or attempting any close. A token from another session is rejected and cannot close a same-numbered registration in the receiving session. The foreign token is consumed by the failed call, so its descriptor is dropped; its original session still retains its own registration and can account for it during its own cleanup. This identity is process-local, private, non-forgeable through the public API, and does not rely on recyclable raw FDs or globally allocated numeric session IDs.

## 8. Input close callback and reentrancy

Input's libinput close callback currently needs a mutable borrow of the same AureaSession used by the coordinator. A failed borrow currently causes a log entry and leaves the registration for later session cleanup.

The target architecture must guarantee that normal libinput teardown runs:
- on the correct owner thread;
- outside any active mutable borrow used for libseat dispatch;
- while the AureaSession is still alive;
- before the coordinator removes the corresponding participant/resource tracking.

If a close callback cannot complete its registration close, it must return or record a structured failure to its owning teardown path. It must not erase the only local association and pretend success.

Do not solve this by adding a second Seat, a global lock around libseat, forcing the Seat to Send/Sync, or calling consumer teardown from inside the libseat callback.

## 9. Disable and forced revocation

The graceful Disable path remains defined by documents 18, 20 and 25:

1. Mark PausePending and reject new session opens.
2. Return from libseat dispatch and release the session borrow.
3. Quiesce each live session participant.
4. Each participant stops I/O, drops duplicates and closes its registrations.
5. Collect explicit participant outcomes.
6. Acknowledge Disable only after the required graceful conditions are met, subject to the verified libseat deadline/fail-safe contract.

If a participant cannot prove quiescence before the libseat deadline, the architecture must distinguish graceful acknowledgement from backend-forced revocation.

Forced revocation is an emergency loss of access, not successful consumer cleanup. The coordinator must:
- mark the affected session and resources unavailable/Failed;
- prevent new opens and reuse of stale descriptors;
- preserve which participants and registrations had uncertain cleanup;
- notify each domain to invalidate access-dependent state;
- require controlled teardown/reconstruction before recovery;
- never convert forced revocation into a Quiesced result.

The exact libseat behavior and deadline must be verified against the selected backend/version before implementation. This document does not invent a numeric deadline or assume that a forced revoke closes every userspace duplicate.

## 10. Hot-unplug and device disappearance

Physical removal and session revocation are different events.

On hot-unplug:
- the owning domain stops new operations for the affected device;
- the domain invalidates its device identity/generation and cancels or resolves in-flight work according to its provider contract;
- the consumer releases its descriptor and returns the session registration;
- the session owner records the close result;
- the domain publishes removal only after its own state transition is authoritative.

A removed path must not be reopened as if it were the same device. Reappearance is a new domain observation and must be revalidated.

If hot-unplug races with Disable or shutdown, the coordinator must serialize state transitions on the owner thread and avoid double-closing or losing the registration association. The specific event ordering is left to the concrete provider integration.

## 11. Normal shutdown and final Drop

Normal shutdown is an explicit operation, not a reliance on Drop:

1. Stop admission.
2. Stop presentation and dependent consumers according to the composition graph.
3. Quiesce every session participant.
4. Release consumer descriptors and close each registration, recording every result.
5. Resolve or explicitly retain the unresolved cleanup state according to the approved failure policy.
6. Remove the libseat event source.
7. Destroy AureaSession on its owner thread only when no live consumer can use it.
8. Join workers before destroying resources they may access.

Drop remains a last-resort best-effort safeguard. It cannot replace explicit shutdown, cannot report structured aggregate success and must not be used to claim that all descriptors or registrations were cleanly released.

If the process must terminate while some backend state remains uncertain, diagnostics must say so. Do not report a clean shutdown.

## 12. Ownership and dependency boundaries

- Domain consumers own their provider/context and descriptor duplicates.
- Aurea Session owns Seat and libseat registration handles.
- The coordinator owns transition sequencing and aggregate outcome tracking.
- AURORA Runtime owns generic service start/rollback/stop, not session-device close policy.
- Shell owns presentation and does not receive raw descriptors.
- No domain may close another domain's registration.
- No generic hardware manager, global device registry or cross-domain descriptor sharing is implied.

## 13. Decisions left open

This contract does not choose:
- exact Rust result types or state enums;
- whether a future libseat close API/backend offers retry-safe errors;
- the concrete retained-record strategy for consumed-on-error handles;
- the final aggregation/reporting structure for multi-device cleanup;
- the numeric Disable deadline or forced-revocation mechanics;
- the event ordering for a concrete hotplug provider.

Each must be resolved from the selected libseat version/backend and the actual consumer resource graph before implementation. No speculative retry API or generic cleanup framework is authorized.

## 14. Related contracts

- [Session Disable — Quiescence and Acknowledgement](18-SESSION-DISABLE-QUIESCENCE-ACKNOWLEDGEMENT.md)
- [Session Coordinator — Dispatch and Failure Policy](20-SESSION-COORDINATOR-DISPATCH-AND-FAILURE-POLICY.md)
- [Desktop Composition — Startup Failure and Rollback](23-DESKTOP-COMPOSITION-STARTUP-ROLLBACK.md)
- [Desktop Composition — Normal Shutdown](24-DESKTOP-COMPOSITION-NORMAL-SHUTDOWN.md)
- [Session Coordinator — Desktop Integration Boundary](25-SESSION-COORDINATOR-DESKTOP-INTEGRATION.md)
- [Aurea Session — Domain Device Access and Resource Ownership](26-SESSION-DOMAIN-DEVICE-ACCESS-OWNERSHIP.md)

No code, API, test, build, CI, ISO or hardware change is authorized by this document.
