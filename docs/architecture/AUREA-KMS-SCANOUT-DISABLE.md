<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- AureaOS — Copyright (C) 2026 Alessandro Ceccarelli -->

# KMS Scanout Disable and Device Teardown

## Status

Architecture contract and implementation gap analysis. This document does not
claim that scanout disable is implemented and does not authorize framebuffer,
GBM, DRM descriptor or Session registration retirement.

## 1. Current implementation boundary

The current KMS atomic path can build canonical property writes, validate the
exact request with `TEST_ONLY`, and submit a token-bearing nonblocking atomic
request. The native submission adapter always sets
`DRM_MODE_ATOMIC_NONBLOCK | DRM_MODE_PAGE_FLIP_EVENT`; a successful ioctl
return therefore records kernel acceptance, not completion.

The modeset property bundle already identifies the mutable properties needed
for the inverse operation: connector `CRTC_ID`, CRTC `MODE_ID` and
`ACTIVE`, and plane `FB_ID` and `CRTC_ID`. The request validator can
compare zero-valued detach writes with caller-supplied prior-state snapshots.
However, the repository does not yet assemble a concrete, descriptor-scoped
property catalog and prior-state snapshot into an executable shutdown path.
The existing modeset builder only creates an active modeset.

`DisplayDeviceRuntime::disable_output_scanout` is a lifecycle boundary that
accepts caller-provided confirmation; it does not itself issue the DRM atomic
disable. It must not be called as if it were the hardware operation.

Unregistering the DRM event source and draining multi-CRTC token routes only
makes the old event stream unreachable. It does not disable a CRTC, detach a
plane, or prove that a framebuffer is no longer being scanned out.

## 2. Required ownership and property inputs

The concrete disable executor must run on the serialized Display owner thread
and use the exact DRM descriptor incarnation owned by the active Session
admission. It must receive a complete, freshly resolved set of mutable atomic
properties for each affected object:

- Connector: `CRTC_ID`.
- CRTC: `MODE_ID`, `ACTIVE`.
- Every plane currently bound to an affected CRTC: `FB_ID`, `CRTC_ID`.

Property IDs and typed handles are descriptor/object-instance scoped. They
must be discarded on disconnect, descriptor close, device reactivation or
object rediscovery. Missing, duplicate, immutable or non-atomic properties
must fail closed.

The executor must also capture the exact prior connector, CRTC and plane
bindings from the same descriptor incarnation. A stale snapshot, an unknown
plane, an unexpected current framebuffer, a generation mismatch, or an
ownership mismatch prevents submission. Do not infer the affected plane set
from a logical output alone: enumerate the physical CRTC's current scanout
bindings and include every plane that must be detached.

## 3. Canonical disable write set

For each physical CRTC being disabled, the intended atomic state transition is:

- Every connector being detached from that CRTC: `CRTC_ID = 0`.
- Every plane being detached from that CRTC: `FB_ID = 0` and
  `CRTC_ID = 0`.
- The CRTC: `ACTIVE = 0` and `MODE_ID = 0`.

Plane source/destination geometry is not needed to express a detached plane;
do not add geometry writes without a kernel-contract reason. Do not write
properties for unrelated CRTCs, connectors or planes. If a plane is shared or
its ownership cannot be proven, reject the request rather than detaching it.

Build one canonical request from the complete affected physical state, reject
duplicate/conflicting object-property writes, and validate it with
`TEST_ONLY | ALLOW_MODESET`. TEST_ONLY success is not a hardware state
change and is never a retirement boundary.

## 4. Submission and completion evidence

The disable path must explicitly distinguish:

1. Prepared: descriptor identity, device/target generations, connector/CRTC/
   plane bindings, current framebuffer ownership and canonical writes are
   captured and validated.
2. Tested: the exact canonical write set passed kernel TEST_ONLY validation.
3. Submitted: the real atomic ioctl was accepted. All old scanout resources
   remain retained.
4. Confirmed disabled: the chosen kernel completion contract proves that the
   submitted state has taken effect. Only this state can authorize scanout
   detach in KMS.
5. Detached: KMS lifecycle ownership is disconnected and returns the exact
   framebuffer registrations eligible for destruction.
6. Retired: concrete framebuffer registrations are destroyed successfully,
   backing allocations and dependent leases are released, then Display output
   and presentation-target generations may be retired.

Do not assume that `PAGE_FLIP_EVENT` is delivered for a CRTC that is being
turned off. Do not use event-source teardown, a timeout, ioctl acceptance, a
vblank from another CRTC, or an unrelated token as completion evidence.

Before implementing submission, verify the Linux DRM atomic UAPI semantics
and the exact Rust wrapper/ioctl interfaces available in this repository.
A blocking atomic commit may be a valid completion boundary only if the
documented kernel contract and wrapper behavior establish that the ioctl
returns after the state change is complete for this operation. Otherwise use
a kernel-supported completion mechanism whose delivery is guaranteed for
disable, or retain the resources in a fail-closed unresolved state. Do not
silently change the existing presentation ioctl's flags for ordinary flips.

## 5. Multi-CRTC and presentation-target rules

The disable unit is a physical presentation target/CRTC, not a connector
record. A connector may share a presentation target with other connector
members. The target may be disabled only when the complete membership policy
proves that no remaining member requires it. Clone-group presentation remains
unsupported; this document does not enable it.

For a device-wide shutdown, prepare the complete affected physical CRTC set
and preserve independent target ownership. A multi-CRTC request must not
collapse multiple framebuffer lifecycles into one connector owner. The
executor must record exactly which physical targets and old framebuffer
registrations are covered by the accepted request. Partial or ambiguous
completion leaves every possibly scanned-out framebuffer retained.

The event stream may be unregistered before disable only if the selected
disable completion strategy does not depend on that stream. If completion
requires DRM events, unregister must happen after those events have been
consumed and correlated, not before.

## 6. Session and descriptor teardown ordering

The required successful shutdown order is:

1. Stop new Display/KMS submissions and freeze topology mutation.
2. Execute and confirm atomic scanout disable for every owned physical target.
3. Disconnect KMS presentation targets and obtain exact framebuffer IDs.
4. Destroy framebuffer registrations and release GBM backing allocations and
   dependent renderer/client leases.
5. Verify Display has no active outputs, targets, framebuffer guards,
   transitions or pending ownership.
6. Unregister the DRM event source when no longer needed.
7. Drop GBM and KMS descriptor duplicates.
8. Complete Display descriptor close.
9. Return the original Session device token to Aurea Session.
10. Close the Session only after every admitted device token has been returned.

The current `DisplayDeviceOwner::shutdown` removes the event source and
drains single- and multi-CRTC routes, then retries completed-framebuffer
retirement. It does not yet orchestrate the physical scanout-disable sequence
for every active output. Display close therefore rejects teardown while
output/target generations, active mode blobs or framebuffer guards remain.
The worker must retain the owner and Session registration on this failure;
dropping the owner or closing Session is not a valid recovery strategy.

The worker must retain the Display owner, Session token and Session itself
when teardown is unresolved. A future owner-level shutdown result must make
resource retention explicit and prevent normal Session close while any
Display consumer still owns or may use the admitted descriptor. Do not use
`mem::forget`, forced descriptor closure, or Drop as a substitute for
successful ordered teardown.

## 7. Implementation sequence

1. Introduce a descriptor-scoped scanout-state snapshot and exact property
   catalog assembly for connectors, CRTCs and all active planes.
2. Add a small atomic disable write builder with explicit identity and
   prior-state validation; keep it separate from the active modeset builder.
3. Verify and document the kernel/wrapper completion contract before choosing
   blocking or event-based submission.
4. Add a dedicated KMS disable submission/lifecycle path; do not reuse normal
   page-flip completion assumptions.
5. Expose the operation through KmsManager and DisplayDeviceRuntime with
   target-generation validation and serialized ownership.
6. Integrate DisplayDeviceOwner shutdown so resources and Session tokens are
   retained on every incomplete or ambiguous result.
7. Only then connect confirmed disable to existing framebuffer retirement and
   output/target generation teardown.

No tests, builds, CI jobs, ISO creation or hardware validation are implied by
this architecture document. They remain deferred until the migration block is
complete and the repository is ready for validation.

## 8. Physical scanout snapshot foundation

`aurea-kms/src/resources/scanout_state.rs` now provides
`scan_physical_scanout_state`. It enumerates connectors, CRTCs and every
plane from one DRM resource query and records the current values and complete
property descriptors for each object. The result is sorted by object ID and
fails as a whole if an object query fails, a required state property is absent,
or a required property name is ambiguous.

The snapshot includes connector `CRTC_ID`, CRTC `MODE_ID`/`ACTIVE`, and
plane `FB_ID`/`CRTC_ID`. It is read-only and does not cache typed property
handles. It is an observation, not a reservation or proof that the state is
unchanged at submission time. The later disable preparation must resolve
mutable atomic property handles from these exact descriptors and retain the
active device/target generation tuple. Kernel TEST_ONLY and commit-time
validation remain mandatory.

This foundation deliberately does not yet construct disable writes, submit an
ioctl, choose a completion strategy, detach KMS lifecycle state or release any
framebuffer. No tests or builds were run.

## 9. Single-CRTC disable write preparation

`aurea-kms/src/atomic/scanout_disable.rs` now provides
`build_scanout_disable_plan`. The caller supplies the typed CRTC handle and
the complete typed connector/plane handle sets it believes are attached to
that physical target. The builder compares those exact IDs with the physical
snapshot and rejects omitted, unrelated or duplicate handles and duplicate
snapshot object identities.

For the matched objects it resolves the exact mutable atomic property names
from the snapshot catalogs and constructs only the detach writes:
connector `CRTC_ID = 0`, each attached plane `FB_ID = 0` and
`CRTC_ID = 0`, and CRTC `MODE_ID = 0` and `ACTIVE = 0`. It also returns
the prior CRTC and plane bindings needed by the existing state-change
validator. Property resolution rejects missing, duplicate, non-atomic and
immutable properties.

The result is a prepared write set only. It is not TEST_ONLY validated,
submitted, completion-confirmed or connected to presentation lifecycle
retirement. The caller must still prove that the typed handles and snapshot
belong to the same live DRM descriptor incarnation and active device/target
generation. The snapshot can become stale; kernel TEST_ONLY and commit-time
validation remain required.

No tests or builds were run.

## 10. TEST_ONLY validation of a prepared disable plan

The disable plan now keeps its canonical writes and prior-state bindings
private. Read-only accessors expose the prepared writes and bindings without
allowing callers to mutate the plan after construction.

`validate_scanout_disable_plan` converts that exact write set into the
canonical atomic request, submits it through the existing
`validate_atomic_request` path with `TEST_ONLY | ALLOW_MODESET`, and checks
the resulting CRTC and plane state transitions against the captured prior
bindings. A successful return is a `ValidatedAtomicRequest` containing the
same canonical writes that passed TEST_ONLY.

The builder also rejects invalid CRTC ACTIVE values and connector/plane
references to CRTCs absent from the same physical snapshot. An inactive CRTC
is not automatically rejected: stale connector or plane bindings may still
need explicit detach writes, and the complete observed state is what matters.

This is still not a real commit. It provides no hardware completion evidence,
does not change presentation lifecycle, and cannot authorize framebuffer
retirement. Descriptor-incarnation and target-generation ownership must
remain held by the serialized Display owner throughout the later operation.

No tests or builds were run.

## 11. Blocking atomic disable completion path

The Linux DRM UAPI documents `DRM_MODE_ATOMIC_NONBLOCK` as returning
immediately instead of waiting for the changes to be applied. The dedicated
disable adapter therefore submits the validated physical disable request
without `NONBLOCK` and without `PAGE_FLIP_EVENT`, retaining
`ALLOW_MODESET`. This avoids depending on a page-flip event from a CRTC
whose active state is being removed.

The implementation is isolated in
`aurea-kms/src/atomic/scanout_disable_submit.rs`. Its input is the distinct
`ValidatedScanoutDisableRequest` type, which can only be obtained from
`validate_scanout_disable_plan`; the normal token-bearing page-flip
submission path continues to accept the generic `ValidatedAtomicRequest`
and retains its existing nonblocking/event flags.

A successful blocking ioctl returns `KmsScanoutDisableCompletion` for the
exact physical CRTC. This is completion evidence for the atomic state update,
not permission to free buffers by itself: the Display owner must still verify
the target/device generation, detach the corresponding KMS lifecycle state,
destroy framebuffer registrations and release backing allocations in order.
An ioctl error produces no completion token and leaves all resources retained.

The behavior follows the Linux DRM UAPI definition of
`DRM_MODE_ATOMIC_NONBLOCK` and the atomic modeset documentation. It does not
claim identical timing or failure behavior across all hardware; driver/kernel
errors remain fail-closed. No tests or builds were run.

## 12. Modular scanout-disable implementation

The scanout-disable preparation module has been split into a dedicated
directory instead of growing as a single source file:

- `atomic/scanout_disable/types.rs`: immutable plan and validated-request types.
- `atomic/scanout_disable/errors.rs`: preparation and validation errors.
- `atomic/scanout_disable/builder.rs`: physical inventory checks and canonical writes.
- `atomic/scanout_disable/validate.rs`: TEST_ONLY and prior-state validation.
- `atomic/scanout_disable/mod.rs`: narrow module exports.
- `atomic/scanout_disable_submit.rs`: separate blocking ioctl adapter.

The former 371-line `scanout_disable.rs` has been removed. The largest file in
this focused subsystem is now the builder at approximately 200 lines; the
remaining responsibilities are isolated in small files. The normal atomic
presentation adapter remains separate and unchanged.

This is a structural refactor only; no tests or builds were run.

## 13. Completion evidence is mandatory for lifecycle detach

The confirmed-detach boundary now consumes a non-Clone
`KmsScanoutDisableCompletion`. The evidence carries the physical CRTC and
the device generation supplied for the blocking submission. The KMS
presentation coordinator checks both against the registered output and the
currently active generation authority before it removes any output/target
lifecycle state or returns framebuffer IDs.

The Display runtime independently checks the completion's device generation
against its own active device generation before entering KMS. A stale
completion from a previous device activation, or a completion for another
CRTC, is rejected before framebuffer ownership can change. The completion
value is consumed by the detach call so the same proof cannot be reused for a
second output.

This closes the previous API gap where callers could invoke
`disconnect_after_scanout_disabled` without presenting evidence of a
successful blocking disable. The evidence currently binds the CRTC and
generation; descriptor-to-device identity binding remains part of the
remaining integration work and must be completed before this path is treated
as production-ready. No tests or builds were run.

## 14. Display-owned blocking disable sequence

A detached output may legitimately have no active mode blob when it
was registered but never modeset. The Display runtime exposes
`confirm_detached_mode_absent` for this case. It accepts the detach evidence
only when the matching CRTC has neither an active mode owner nor a deferred
mode-blob retirement. It marks the mode-retirement portion complete without
creating, destroying or transferring a mode resource. Outputs with an active
or deferred mode blob must continue through the normal explicit destruction
path.

The Display runtime now owns the ordered operation through one method:
`disable_output_scanout(device, registry, output, generation, validated)`.
It verifies the active device and output generations, checks that the
validated physical CRTC is the output's CRTC, preserves the existing
clone-group rejection, and asks KMS to preflight lifecycle ownership before
issuing the blocking ioctl. Only the returned single-use completion is then
passed to the KMS detach operation. The exact framebuffer IDs returned by
that detach are retained in Display's detached-output record for the
existing guarded destruction and generation-retirement sequence.

The preflight rejects shared presentation targets, outstanding single-CRTC
pending tokens, pending lifecycle frames, and incomplete multi-CRTC event
reservations. The same conditions are rechecked at detach. This is
intentionally fail-closed: Display will not disable hardware first and only
then discover that KMS cannot safely detach the corresponding owner.

The KMS manager exposes the blocking ioctl and the lifecycle preflight as
separate narrow operations; it does not own Display's output registry or
framebuffer guards. The Display entry point requires the Session-derived `LinuxDrmDevice`
wrapper and checks its descriptor-derived `DrmDeviceIdentity` against the
active Display runtime. The wrapper itself derives identity from descriptor
metadata and rejects a mismatch with the admitted candidate. The snapshot,
validated request and completion preserve that identity and the active device
generation across the complete disable/detach path. This path remains an
integration foundation until the remaining teardown/resource owners are
connected; no claim of production-ready full-device shutdown is made. No tests or builds were run.

## 15. Descriptor identity and generation binding

The Session DRM wrapper no longer accepts a caller-supplied identity without
checking it. `LinuxDrmDevice::try_from_session_descriptor` derives the
kernel device number from the already-open descriptor using
`DrmDeviceIdentity::from_fd`, rejects a missing identity or mismatch, and
only then constructs the wrapper. Descriptor clones repeat the same check.
The desktop Display owner closes the rejected Session token through the
existing rollback path if wrapper construction fails.

The physical scanout snapshot is now created from this verified
`LinuxDrmDevice` and an explicit non-zero active device generation. Its
identity, generation and inventories are not publicly mutable or constructible
by external callers; read-only accessors expose the captured observation.
The disable plan copies this binding, TEST_ONLY validation requires the same
verified device identity, and the resulting non-cloneable validated request
retains both identity and generation.

The blocking submit adapter requires the verified DRM wrapper and rejects
identity or generation mismatch before issuing the ioctl. Its completion
evidence carries the same identity, generation and physical CRTC; Display
checks the identity again before consuming the evidence for detach. Thus the
descriptor-derived identity and active device generation now follow the
snapshot through validation, physical submission and lifecycle detach.

The generation is supplied by the serialized Display owner at snapshot time;
the scanout snapshot remains a point-in-time observation, not a reservation.
TEST_ONLY and the real atomic commit remain separate kernel validation
boundaries. No tests or builds were run.


## 16. Event-stream teardown proof and pending-frame retirement

The KMS presentation coordinator now records an explicit event-stream teardown
state. The state is established only by the existing single-CRTC or multi-CRTC
route-drain entry points, whose caller contract requires that the DRM event
source has already been permanently unregistered. After each drain, KMS
recomputes the state from both routers; it becomes detached only when neither
router retains a pending CRTC submission.

A pending lifecycle frame is not cancelled when its token route is drained.
Its framebuffer remains owned by the lifecycle. Scanout-disable preflight may
accept that pending frame only after the event-stream teardown proof is
established and the target has no pending token. The blocking atomic disable
must still return matching completion evidence before
`disconnect_after_scanout_disabled` can consume the lifecycle and return both
pending and current framebuffer identities.

Once the event stream is detached, KMS rejects new output registration and
frame submissions for that coordinator. This prevents a stale owner from
restarting presentation after teardown has begun. The event-stream proof does
not itself authorize framebuffer destruction, mode retirement, descriptor
close or Session token return.

No tests, builds, formatting, CI jobs, ISO creation or hardware validation
were run for this change.

## 17. Desktop shutdown integration boundary

The lower-level physical disable chain is present in the repository:

- `scan_physical_scanout_state` provides the descriptor-scoped physical
  connector/CRTC/plane observation.
- The dedicated disable builder and TEST_ONLY validator produce a
  `ValidatedScanoutDisableRequest` bound to descriptor identity and active
  device generation.
- `KmsManager::submit_scanout_disable_blocking` submits the exact validated
  request and returns `KmsScanoutDisableCompletion` only after the blocking
  ioctl succeeds.
- `DisplayDeviceRuntime::disable_output_scanout` checks output and device
  generations, rejects unsupported shared-CRTC membership, performs KMS
  preflight, consumes the completion for lifecycle detach and retains exact
  framebuffer identities.
- Display exposes guarded framebuffer retirement and
  `complete_output_retirement_batch`, which coordinates output generations,
  physical scanout-group membership and detached target state after both
  framebuffer and active mode-blob retirement have completed.

These primitives are not yet composed by `DisplayDeviceOwner::shutdown`.
The Desktop owner currently has no complete orchestration that discovers all
active logical outputs for its device, builds and validates the exact disable
plan for every physical CRTC, destroys returned framebuffer guards, retires
the corresponding mode blobs, and commits matching output-generation and
scanout-group retirement batches. The global `DisplayTopologyOwner` registry
is also not yet wired into this per-device retirement transaction. This is
the current integration gap: the lower-level disable operation exists, but
hot-unplug teardown is not complete.

The next implementation unit is the owner-level, per-device retirement
coordinator. It must take a stable exact output/generation snapshot, group
outputs by physical target, preflight complete target membership, and retain
all resources and Session ownership on any failed or ambiguous step. It must
not mutate the global output registry until the device-local retirement
transaction has returned exact retired output identities. A subsequent
serialized commit can then retire those identities from the global registry
using its generation authority. No tests, builds, CI jobs, ISO creation or
hardware validation were performed.
