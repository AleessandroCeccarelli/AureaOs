<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AURORA Session Coordinator — Owner-Thread Dispatch and Failure Policy

**Status:** architecture contract for the first native session coordinator. It defines sequencing and fail-closed behavior, not Rust API names or implementation. No build, test, CI, ISO or hardware validation was performed or authorized.

## 1. Decision summary

Aurea Session and every resource opened through it have one owner-thread
context. The composition root owns the coordinator and the participant set.
AURORA Runtime does not own the libseat object and does not participate in
the Disable acknowledgement protocol.

The coordinator processes libseat transitions in two distinct phases:

1. Dispatch libseat while briefly borrowing Aurea Session.
2. After that borrow has ended, synchronously quiesce the currently
   registered session-bound participants; then reacquire the session borrow
   to acknowledge Disable.

The coordinator must not move the seat, its RefCell, or session-owned
descriptors across threads. No global event bus, generic runtime
pause/resume methods or detached supervisor is introduced.

## 2. Owner-thread ownership

The composition root owns:

- the single Aurea Session instance;
- the event-loop registration used to dispatch its libseat FD;
- the session coordinator;
- the live participant registrations;
- the ordered startup, rollback and shutdown sequence.

A participant registration exists only while its consumer is constructed
and owns session-managed resources. Registration is removed after the
consumer has released those resources. The coordinator does not infer
participants from crate names or static service catalog entries.

The coordinator may hold references to participant controllers, but it does
not take ownership of their domain policy. Display owns DRM/KMS teardown;
Input owns libinput teardown; a future HID provider owns its protocol
teardown.

## 3. Dispatch cycle

The required semantic cycle is:

1. The event loop reports the libseat FD readable.
2. The owner briefly borrows Aurea Session and dispatches libseat.
3. The libseat callback performs bounded bookkeeping only. On Disable it
   marks PausePending and rejects new device opens; it does not call
   participant code.
4. Dispatch returns and the mutable session borrow is released.
5. The coordinator observes the pending Disable transition.
6. The coordinator invokes every currently registered required participant
   on the owner thread, in a deterministic order.
7. Each participant stops admission and device I/O, releases duplicated
   descriptors, closes its session registrations, and returns an explicit
   result.
8. If all participants report Quiesced, the coordinator borrows the session
   again and acknowledges Disable.
9. The session enters DisableAcknowledged and the coordinator publishes the
   completed transition to its local composition clients.

The coordinator must process a pending Disable before dispatching another
normal session-bound work batch. New device opens remain rejected from the
moment PausePending is set.

Participant teardown must run outside the mutable RefCell borrow used by
dispatch. This is necessary for libinput close callbacks to borrow the same
Aurea Session and close their registrations.

## 4. Participant execution and boundedness

Pause callbacks execute synchronously on the owner thread in the first
reconstruction. They must not:

- wait for an event that requires the same owner thread to dispatch;
- perform unbounded discovery, retries or arbitrary provider I/O;
- wait on a worker that is itself waiting for an owner-thread response;
- retain session-managed descriptors after reporting Quiesced;
- acknowledge Disable themselves.

Each participant must have a defined bounded teardown operation and return
one of:

- **Quiesced:** no new session-bound I/O can start; in-flight operations are
  stopped or completed; duplicated descriptors and Aurea Session
  registrations owned by the participant are released.
- **Failed:** the participant cannot prove those conditions. The result
  includes a stable participant identity and private diagnostic detail.

A timeout is a Failed result, never implicit success. The coordinator must
not use a generic "best effort completed" result as proof of quiescence.

The pinned Rust dependency is `libseat = 0.2.4`. Its exact Disable callback
source states that the event must be acknowledged with
`libseat_disable_seat` **shortly after receipt** and that seat devices may be
forcibly revoked if the recipient does not acknowledge in time. The public
0.2.4 API documentation does not publish a numeric deadline or a portable
backend-independent duration. `Seat::disable()` documents the postcondition
that seat devices must not be used until Enable; `Seat::dispatch(0)` is
non-blocking and therefore suitable for readiness callbacks.

The selected backend is runtime-dependent (`LIBSEAT_BACKEND` may select one,
otherwise libseat chooses the first successful backend). Consequently, a
numeric participant budget cannot be inferred from the crate version alone.
Do not invent a fixed millisecond timeout. Before enabling participant
quiescence in production, document the supported backend set and inspect its
actual acknowledgement/revocation behavior. The coordinator must nevertheless
be bounded: no participant may block waiting on this owner loop, and the
Disable path must not perform unbounded discovery, retries or I/O. Any
backend-specific time budget must be derived from that backend's documented
contract and leave time for event dispatch and the acknowledgement call.

## 5. Disable failure policy

If any required participant returns Failed or exceeds its backend-derived
budget:

1. Keep the composition in a failed/pause-pending safety state; reject new
   opens and normal operations that require the seat.
2. Mark the failed participant and every resource whose state is uncertain
   unavailable. Never publish a successful graceful quiescence result.
3. Apply an explicit backend-specific emergency policy for the mandatory
   Disable acknowledgement. The public libseat contract requires prompt
   acknowledgement and warns of forced revocation if it is missed; it does
   not define a portable numeric grace period. Do not silently leave this
   decision to an unbounded wait or claim that acknowledgement proves
   participant teardown succeeded.
4. Regardless of acknowledgement outcome, do not continue normal desktop
   operation with the affected session or reuse old descriptors.
5. Record private diagnostics and enter controlled session recovery or
   desktop shutdown.

If the acknowledgement deadline expires, libseat may forcibly revoke the
seat devices. That is an emergency consequence, not a successful pause and
not proof that participant teardown completed. The application must remain
in Failed state and must not reuse old descriptors or publish devices as
available.

This policy deliberately prefers truthful fail-closed state over falsely
acknowledging a safe pause. It does not promise that a failed participant can
be made safe by waiting longer. A separate backend-specific review may
refine emergency behavior only if it preserves libseat's documented
requirements; it must not silently weaken this rule.

If every participant reports Quiesced but `Seat::disable()` itself fails,
the session also enters Failed. No participant is resumed and no new device
open is permitted.

## 6. Enable and recovery

Enable is handled by the same owner-thread coordinator:

1. Dispatch records the seat activation.
2. Aurea Session becomes eligible to grant new device registrations.
3. Each participant reacquires its own resources through Aurea Session.
4. Each participant verifies device identity, capabilities and operational
   state.
5. Only after successful verification does that participant publish
   availability and accept new work.

Enable does not restore old descriptors, reuse old endpoint generations or
declare all services ready at once. A participant that fails reacquisition
remains unavailable without preventing unrelated participants from
recovering, unless a higher-level required dependency explicitly prevents
desktop readiness.

A session in Failed state is not automatically reset by Enable. Recovery
requires a controlled owner decision that establishes a valid session and
reconstructs affected consumers; the implementation must not infer recovery
from a single activation event.

## 7. Startup, rollback and shutdown

Startup must avoid synchronous owner-thread deadlock:

1. Create the event loop and establish the session owner context.
2. Open Aurea Session and register its event source.
3. Construct session-bound consumers using that same session instance.
4. Register each consumer as a participant only after its teardown path is
   available.
5. Start dispatch before any service is allowed to synchronously request
   owner-thread work.
6. Publish readiness per service after its own initialization succeeds.

If startup fails, roll back only resources already constructed, in reverse
dependency order, on the owner thread. Participant registrations are removed
after teardown.

Normal shutdown stops new admission, stops domain services and consumers,
releases every session-managed registration, removes the session event
source, and closes Aurea Session last. A failed consumer must not be hidden
by dropping the session first.

AURORA Runtime retains its technology-neutral `ServiceLifecycle` contract.
The composition root coordinates owner-thread resources around the runtime;
it does not force `AureaSession` into `Send + Sync`.

## 8. Device release and partial failure

The coordinator must distinguish consumer quiescence from successful libseat registration closure. Per-device close errors, partial multi-device cleanup and forced revocation are governed by [Session Device Release, Revocation and Partial-Failure Contract](27-SESSION-DEVICE-RELEASE-REVOCATION-FAILURE.md). An unresolved registration is not Quiesced and must remain visible in aggregate failure reporting.

## 9. Decisions intentionally not made

This contract does not choose:

- exact Rust trait, callback or coordinator type names;
- participant storage representation;
- a numeric deadline before the supported libseat/backend contract is
  verified;
- a cross-thread command channel before a real consumer requires one;
- generic participant discovery or registration infrastructure.

These are implementation details to decide only when the corresponding
concrete consumer boundary is being reconstructed. Do not modify
Aurea Session, Input, Display or AURORA Runtime until the coordinator
contract and participant teardown requirements are reviewed together.

## 9. References

- [Session Coordinator — Desktop Integration Boundary](25-SESSION-COORDINATOR-DESKTOP-INTEGRATION.md)

- [Session Disable — Quiescence and Acknowledgement](18-SESSION-DISABLE-QUIESCENCE-ACKNOWLEDGEMENT.md)
- [Session Pause — Participant Inventory](19-SESSION-PAUSE-PARTICIPANT-INVENTORY.md)
- [Desktop Composition — Session Ownership](17-DESKTOP-COMPOSITION-SESSION-OWNERSHIP.md)
- Rust libseat `Seat::disable` API:
  https://docs.rs/libseat/0.2.4/libseat/struct.Seat.html
- Rust libseat Disable callback implementation:
  https://docs.rs/libseat/0.2.4/src/libseat/ffi_seat_listener.rs.html
- Rust libseat 0.2.4 `Seat::dispatch` and `Seat::disable` API:
  https://docs.rs/libseat/0.2.4/libseat/struct.Seat.html

No implementation or runtime validation was performed. No build, test, CI,
ISO or hardware campaign is authorized by this document.
