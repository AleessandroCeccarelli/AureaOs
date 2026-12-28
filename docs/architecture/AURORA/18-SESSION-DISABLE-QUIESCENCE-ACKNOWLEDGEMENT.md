<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AURORA Session Disable — Quiescence and Acknowledgement Contract

**Status:** architecture contract for the libseat Disable path. Based on
current `aurea-session`, `aurea-input-linux`, AURORA Runtime and Rust
libseat API source review. No implementation change or runtime validation was
performed. No build, test, CI, ISO or hardware validation is authorized.

## 1. Problem statement

The current `AureaSession::open()` callback translates
`SeatEvent::Disable` into `SessionEvent::Pause` and queues it. It does
not call `seat.disable()` inside the callback. After libseat dispatch
returns, `AureaSession::dispatch()` collects the transition, marks the
session inactive and sets `disable_pending`. The composition owner must
then quiesce the live participants and call
`AureaSession::acknowledge_disable()` explicitly.

The low-level deferred-acknowledgement primitive is implemented. The
composition-owned coordinator that proves participant quiescence before
acknowledgement is not implemented, so the production Desktop path does
not yet guarantee end-to-end Disable ordering.

There is a second constraint: `AureaSession` is accessed by the Input
adapter through `Rc<RefCell<AureaSession>>`. If a coordinator invokes
consumer teardown while it still holds the mutable RefCell borrow used to
dispatch the libseat event, consumer close callbacks can fail to borrow the
session and release their libseat registrations.

Both ordering and borrow lifetime must be explicit in the contract.

## 2. Required state machine

The session owner must represent these states:

| State | New device opens | Existing device close | Meaning |
|---|---|---|---|
| Inactive | Rejected | Allowed for cleanup | Seat not active |
| Active | Allowed | Allowed | Normal operation |
| PausePending | Rejected immediately | Allowed | Disable received; consumers must quiesce |
| DisableAcknowledged | Rejected | Cleanup only | libseat disable acknowledgement completed |
| Failed | Rejected | Best-effort cleanup | Safe session operation cannot be guaranteed |

The Disable transition is:

```text
Active
  -> PausePending
  -> consumers quiesced and registrations closed
  -> libseat disable acknowledged
  -> DisableAcknowledged
```

The Enable transition is:

```text
DisableAcknowledged / Inactive
  -> libseat Enable received
  -> Active
  -> consumers reacquire and revalidate independently
  -> services publish availability only after verification
```

A session being Active means libseat access is available. It does not mean
every service or endpoint has completed its own recovery.

## 3. Callback and dispatch contract

The libseat callback must do only bounded, non-blocking bookkeeping:

- record that Disable is pending;
- move the session's logical state to PausePending immediately;
- reject new `open_device` requests;
- make the pending transition observable to the owner after dispatch.

It must not acknowledge Disable before consumers have quiesced. It must not
wait on a cross-thread channel, block for service startup, run arbitrary
provider I/O, or invoke consumer teardown while the session's
`RefCell<AureaSession>` mutable borrow is held.

The owner-thread dispatch cycle is:

1. Borrow the session mutably and call libseat dispatch.
2. The callback records PausePending and queues a semantic transition.
3. Dispatch returns to the owner.
4. Release the mutable session borrow.
5. The composition/session coordinator invokes the bounded pause operation
   for each registered session-bound participant.
6. Participants stop new I/O, invalidate access-dependent state, destroy
   their consumers as required, drop duplicated descriptors and close their
   Aurea Session registrations.
7. Once all required participants report quiescence, the owner borrows the
   session again and acknowledges Disable with `Seat::disable()`.
8. The session records DisableAcknowledged and publishes the completed
   transition.

The acknowledgement must occur promptly within libseat's required window.
The coordinator must not defer it to an unrelated future event, timer or
user interaction. The pause participant contract must have a bounded
completion policy.

This staged dispatch is the required semantic shape. Exact Rust method names,
callback types and storage layout remain subject to the API review.

## 4. Why the mutable borrow must end before participant callbacks

The current Input session adapter stores an `Rc<RefCell<AureaSession>>`.
Its libinput `close_device` implementation borrows the same session
mutably to call `AureaSession::close_device()`.

If the event-loop owner calls `AureaSession::dispatch()` while holding a
mutable RefCell borrow and then tears down libinput synchronously inside
that call, libinput's close callback attempts a nested mutable borrow. The
adapter currently logs a borrow failure and cannot close the corresponding
session registration through its normal path.

Therefore, the owner must first finish libseat dispatch and release the
RefCell borrow, then run participant teardown, then reacquire the session
to acknowledge Disable. This ordering is a correctness requirement, not
just a code-style preference.

## 5. Pause participant contract

Participants are registered by the composition/session coordinator, not
by AURORA Runtime and not by a global event bus.

A participant is included only if it owns resources that must stop using
libseat-granted devices. Examples include the active DRM/KMS device owner
and the libinput context. A sysfs-only lighting provider is not automatically
a libseat participant; it still observes the relevant power and permission
state according to its own provider contract.

A participant's pause operation must:

- reject new operations that require seat access;
- invalidate references that must not survive the pause;
- stop or drain in-flight device operations within a bounded policy;
- release duplicated descriptors and associated session registrations;
- return an explicit quiesced or failed result.

Participants must not call `Seat::disable()` themselves. They do not own
the seat or the acknowledgement.

Resume is not a mirror image that blindly restores old descriptors. The
owner reports that the seat is active; each participant reacquires its own
resources and validates them before publishing availability.

## 6. Failure policy

If any required participant fails to quiesce:

- do not claim a successful graceful pause;
- do not acknowledge Disable as if all resources were released;
- stop new session-bound operations immediately;
- record the failing participant and private diagnostics;
- follow an explicit bounded fail-safe policy for the libseat deadline.

The emergency policy must be derived from the supported libseat backend
contract before production participant orchestration is enabled. The pinned
libseat 0.2.4 API requires prompt acknowledgement and warns that devices may
be forcibly revoked when acknowledgement is late, but it does not publish a
portable numeric deadline. Do not invent a fixed timeout or wait indefinitely.
A timeout or forced revocation is not proof that consumers have stopped
using descriptors. Keep the composition fail-closed and report quiescence
as failed whenever it cannot be proven.

If `Seat::disable()` itself fails, mark the session Failed, reject new
device operations and require controlled session recovery or shutdown.
Do not continue as though the seat is safely inactive.

If a participant reports an indeterminate device operation during pause, its
domain service remains unavailable until it has reacquired and revalidated
the hardware.

## 7. Device release and uncertain cleanup

The distinction between consumer descriptor release, libseat registration closure and forced backend revocation is specified in [Session Device Release, Revocation and Partial-Failure Contract](27-SESSION-DEVICE-RELEASE-REVOCATION-FAILURE.md). A participant must not report Quiesced while it retains an unresolved session-managed resource.

## 8. Relationship with AURORA Runtime

AURORA Runtime retains its technology-neutral `ServiceLifecycle: Send +
Sync` contract with `start()` and `stop()`. It does not own libseat and
does not receive generic pause/resume methods.

The composition/session coordinator owns the participant list and invokes
the pause sequence on the thread that owns Aurea Session. Domain services
retain ownership of their internal provider and endpoint state.

The final service-to-session interaction mechanism remains open. Because
libseat `Seat` is not `Send` or `Sync`, do not pass it, a
`RefCell<AureaSession>`, or raw device descriptors across threads. If a
service must run elsewhere, it receives a narrow command/notification
capability whose implementation routes work to the session owner. Startup
must not synchronously wait on an owner-thread request before that owner
has begun dispatching; the composition sequence must prevent this deadlock.

No generic event bus or runtime supervisor is needed to express this
contract.

## 8. Required decisions before implementation

1. The source-level callback/dispatch/acknowledgement boundary is implemented
   in `aurea-session`; preserve it and do not move participant work into the
   libseat callback.
2. The owner-thread Session source and coordinator are not yet composed by
   Desktop. Implement that composition only on the existing compositor
   worker and existing Calloop loop.
3. Register only consumers that are actually constructed and own
   session-managed resources. The current Desktop entry does not construct
   Input or Display participants.
4. Keep participant teardown outside the mutable Session borrow used by
   dispatch, then acknowledge through `acknowledge_disable()` only after
   every live required participant proves quiescence.
5. Before enabling production participant orchestration, establish the
   supported libseat backend set and its acknowledgement/revocation behavior;
   do not invent a portable numeric deadline.
6. Define Enable recovery and normal shutdown around fresh resource
   acquisition and explicit descriptor/source release.

The next implementation step is the composition-owned Session source and
owner-thread coordinator boundary. Input and Display participation remains
deferred until their concrete teardown paths are composed. Do not add a
second event loop, cross-thread Seat ownership, generic event bus or
speculative participant framework.

## 9. References

- Rust libseat `Seat::disable` documentation:
  https://docs.rs/libseat/0.2.4/libseat/struct.Seat.html
- Rust libseat Disable callback implementation and acknowledgement timing:
  https://docs.rs/libseat/0.2.4/src/libseat/ffi_seat_listener.rs.html

No build, test, CI, ISO or hardware campaign is authorized by this document.

## 10. Backend-specific correction — logind PauseDevice completion

The generic deferred-acknowledgement sequence in sections 1–9 is not
sufficient for the AureaOS Live profile, which explicitly selects
`LIBSEAT_BACKEND=logind`.

In upstream seatd/libseat 0.9.3
(`libseat/backend/logind.c`), a logind `PauseDevice` signal of type
`pause` causes the backend to invoke the registered Disable callback and,
after that callback returns, send `PauseDeviceComplete` itself.
The logind backend's `disable_seat()` implementation is a no-op. Therefore
a later call to `AureaSession::acknowledge_disable()` does not gate or defer
that per-device completion.

The current AureaSession callback only queues `SessionEvent::Pause`.
The Desktop composition processes that event after dispatch returns, so
participant teardown currently happens too late to be proven complete
before the backend's PauseDeviceComplete call.

**This backend-specific source finding supersedes the assumption in sections
1–9 that the later explicit `Seat::disable()` call is the acknowledgement
gate for logind.** The callback/dispatch separation remains necessary to
avoid RefCell reentrancy, but it is not sufficient for the logind protocol.

Before production Input/Display participant orchestration is enabled under
the Live logind profile, a compatible owner-thread protocol must be designed
and verified against the exact native libseat build and logind behavior.
It must distinguish graceful `pause`, forced `force`, and `gone`, and
must not claim graceful quiescence if the backend has already revoked
access or completed the pause notification.

Reference:
https://github.com/kennylevinsen/seatd/blob/0.9.3/libseat/backend/logind.c

See also [Unresolved Compositor Teardown, section 32](30-UNRESOLVED-COMPOSITOR-TEARDOWN.md).

No implementation or runtime validation was performed.
