<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# KMS Presentation Event Identity

**Status:** normative KMS architecture contract. The token-bearing atomic ioctl adapter, bounded raw event decoder, exact-token router, active generation authority and KMS presentation-coordinator integration are implemented at the KMS service boundary. Event-source dispatch through the desktop composition root, confirmed event-stream quiescence/reinitialization and end-to-end retirement integration remain outstanding.

## 1. Decision

Every asynchronous KMS presentation must be correlated using the opaque `user_data` value submitted with that exact atomic commit and echoed by the kernel's `DRM_EVENT_FLIP_COMPLETE` event.

A CRTC ID, frame counter, timestamp, userspace sequence or output generation is not a substitute for this echoed token.

The KMS coordinator now preserves the token from atomic submission through raw event decoding and exact-token completion. This closes the former CRTC-only correlation gap inside the KMS service. It does not by itself establish a production event loop, event-source quiescence, Display-owned guard retirement or Wayland buffer release.

## 2. Implemented token primitive

The KMS crate now exposes `KmsSubmissionToken`, `KmsSubmissionTokenAllocator` and `KmsSubmissionTokenExhausted` from `Aurea-Platform/aurea-kms`.

The token is a nonzero 64-bit value with a private representation. The allocator starts at one, issues each value at most once, and permanently returns an exhaustion error after issuing `u64::MAX`; it never wraps. The event boundary can reconstruct a token from the full kernel `user_data` value, while rejecting zero. This primitive does not yet submit an ioctl, register pending ownership or complete a frame.

## 3. Verified Linux UAPI semantics

The Linux UAPI defines `struct drm_mode_atomic` with a 64-bit `user_data` field. When an atomic commit requests `DRM_MODE_PAGE_FLIP_EVENT`, the kernel returns a `struct drm_event_vblank` in the `DRM_EVENT_FLIP_COMPLETE` event. That event contains the original `user_data`, timestamp, frame sequence and CRTC ID.

For atomic commits, the kernel documentation specifies one event per CRTC included in the commit when `DRM_MODE_PAGE_FLIP_EVENT` is requested. The event is associated with the submitted commit; the returned token is the reliable userspace correlation key.

## 4. Verified drm-rs 0.14.1 limitation

The workspace pins `drm = 0.14.1`.

The inspected `drm::control::Device::atomic_commit` abstraction accepts flags and an `AtomicModeReq`, but no `user_data` argument. Its lower-level call forwards flags and property arrays; it does not expose a caller-selected atomic event token.

The inspected `PageFlipEvent` contains only frame sequence, duration and CRTC handle. The parser reads the kernel event's `user_data` field only as a compatibility fallback when the kernel reports CRTC ID zero; otherwise the original 64-bit token is discarded. The public page-flip event type therefore cannot deliver a full opaque token to AureaOS.

The current `KmsPageFlipRouter` consequently correlates by CRTC and its own pending sequence. That is not equivalent to exact kernel-confirmed submission identity.

## 5. Implemented canonical atomic request

The KMS crate now exposes `AureaAtomicRequest`. `build_atomic_request` retains the deterministically sorted, duplicate-checked AureaOS property writes instead of returning only drm-rs's opaque request value. The canonical request can produce the drm-rs request used for `TEST_ONLY`; `ValidatedAtomicRequest` retains the canonical representation that passed validation and can expose it read-only to the forthcoming native UAPI adapter.

This change preserves the current high-level TEST_ONLY and drm-rs commit path while making the original property arrays available to the UAPI boundary. It does not yet submit a token-bearing atomic commit. The old raw `AtomicModeReq` is no longer the canonical public build result.

## 6. Source-level integration findings

The existing AureaOS request path currently stores only a private `drm::control::atomic::AtomicModeReq` inside `ValidatedAtomicRequest`. Its property arrays are private to drm-rs, so the KMS crate cannot safely recover the arrays from that value for a separate ioctl. The current `build_atomic_request` already has the original typed property writes before conversion; that is the correct point to retain a canonical AureaOS-owned request representation.

The drm-rs 0.14.1 `ControlDevice::atomic_commit` implementation forwards flags and the request's object/count/property/value arrays to `drm_ffi::mode::atomic_commit`. That public call has no caller-supplied `user_data` parameter. The UAPI binding does expose the C-layout `drm_mode_atomic` structure, including all pointer fields and the 64-bit `user_data` field. The gap is therefore not a missing kernel capability or missing structure definition: it is the high-level ioctl wrapper's inability to set that field.

Implementation consequence:

- Keep AureaOS's validated property-write representation as the source of truth.
- Build the sorted, grouped object/property/value arrays in AureaOS code with checked conversions for every array count and pointer-width conversion.
- Keep those arrays alive and immovable for the duration of the ioctl.
- Construct the UAPI `drm_mode_atomic` request with pointers to those arrays, exact approved flags, `reserved = 0`, and the submission token in `user_data`.
- Issue the exact read/write ioctl through a small Rust-only syscall boundary over the session-owned borrowed descriptor.
- Do not use a second independent property builder or infer values from the private drm-rs request.

The implementation uses direct pinned dependencies `drm-sys = "=0.8.0"` and `rustix = "=1.1.7"`. The repository has no committed `Cargo.lock`, so transitive dependency resolution is not yet fully locked.

AureaOS owns a small, auditable Rust adapter for the exact Linux DRM UAPI operations that require the full event token. The first adapter is implemented in `Aurea-Platform/aurea-kms/src/linux_atomic_uapi.rs` and exported as `submit_atomic_request_with_token`.

The implementation:

- consumes the exact `ValidatedAtomicRequest` canonical writes;
- groups sorted writes into the UAPI object/count/property/value arrays;
- checks object counts, array consistency and pointer-width conversions;
- constructs the `drm_sys::drm_mode_atomic` C-layout structure;
- sets `NONBLOCK | PAGE_FLIP_EVENT`, plus `ALLOW_MODESET` only when the validated request permits it;
- places the full nonzero token in `user_data`;
- issues `DRM_IOCTL_MODE_ATOMIC` through Rustix `Updater` on a borrowed `AsFd` descriptor;
- returns the token only after ioctl success.

This adapter is now called by `KmsPresentationCoordinator::submit_frame`. The coordinator reserves the exact token and output lifecycle before ioctl, cancels the exact reservation only on ioctl rejection, and retains accepted submissions until the raw event path reports a matching completion. This is KMS-service integration, not end-to-end compositor/event-loop integration.

The raw event decoder is implemented in `Aurea-Platform/aurea-kms/src/linux_events.rs` and exported as `decode_kernel_events`. It walks concatenated records using the UAPI header length, rejects truncated headers/records and invalid known-record sizes, validates microseconds, preserves unknown records byte-for-byte, and carries the complete 64-bit `user_data` for both flip-complete and vblank events. `receive_kernel_events` now reads directly through Rustix from the borrowed descriptor instead of using drm-rs's lossy event parser. The event batch is decoded as a whole; malformed input returns an error rather than applying a valid prefix.

The remaining event-path requirements are:

1. Build the atomic property arrays using the existing validated AureaOS request representation.
2. Submit `DRM_IOCTL_MODE_ATOMIC` with `NONBLOCK | PAGE_FLIP_EVENT` and any explicitly required `ALLOW_MODESET` flag.
3. Set `drm_mode_atomic.user_data` to an opaque, nonzero, monotonically allocated AureaOS token.
4. Return the token only after the ioctl succeeds; failed submissions must not enter the pending-completion table.
5. Read complete DRM event records from the session-owned descriptor without using a parser that discards `user_data`.
6. Validate every event header length and payload length before reading fields; reject truncated, malformed or unsupported records without mutating presentation state.
7. Decode `DRM_EVENT_FLIP_COMPLETE` and preserve the full 64-bit `user_data`, CRTC ID, kernel frame sequence and timestamp.
8. Treat `DRM_EVENT_VBLANK` separately. It must never complete an atomic page-flip submission.
9. Preserve unknown event payloads for diagnostics without interpreting them as completions.
10. Keep descriptor ownership with Aurea Session. The adapter borrows or uses an explicitly scoped duplicate; it must not independently open a DRM node.

This is a Rust UAPI adapter, not a C/C++ bridge and not a compositor framework. Reuse existing Rust DRM property/resource types where possible; isolate only the missing event-token and ioctl semantics.

## 7.1 Exact Rust dependency and syscall boundary findings

The current `Aurea-Platform/aurea-kms/Cargo.toml` pins `drm = "=0.14.1"` but does not declare `drm-ffi`, `drm-sys` or `rustix` as direct dependencies. The repository root currently has no committed `Cargo.lock`, so the transitive patch versions are not fixed by this repository. A downstream crate cannot rely on a transitive crate being importable as though it were a direct dependency.

Source inspection of the `drm-rs` `v0.14.1` tag establishes:

- `drm` depends on `drm-ffi` with the `0.9.0` compatible-version requirement.
- `drm-ffi` re-exports `drm_sys` internally, but that does not make either crate a direct dependency of `aurea-kms`.
- `drm_ffi::mode::atomic_commit` constructs `drm_mode_atomic` with `..Default::default()` and therefore leaves `user_data` at zero. Its public signature has no token parameter.
- The `drm_mode_atomic` C-layout binding contains `flags`, `count_objs`, four 64-bit pointer/reserved fields, and the 64-bit `user_data` field.
- `drm-ffi`'s ioctl module is private. Its public `mode::atomic_commit` wrapper accepts property arrays but not the complete `drm_mode_atomic` request.
- The `drm-sys` binding exposes the C-layout structure and DRM UAPI constants. The Linux atomic ioctl is read/write command number `0xBC` against DRM ioctl base `'d'`.
- The `drm-ffi` 0.9.x source path already uses Rust-only ioctl internals; it does not provide a public escape hatch for setting `user_data`.

The selected syscall boundary is Rustix's generic unsafe ioctl API rather than a C/C++ bridge. AureaOS now declares `rustix = "=1.1.7"` directly in `aurea-kms`. The reviewed 1.1.7 API exposes `rustix::ioctl::{ioctl, Ioctl, opcode}` and `opcode::read_write<T>(group, number)`, corresponding to `_IOWR(group, number, T)`. Its `Ioctl` contract requires an unsafe implementation to guarantee opcode, pointer, output and platform semantics. The direct UAPI dependency is `drm-sys = "=0.8.0"`, matching the binding generation used by `drm-ffi 0.9.0` under `drm 0.14.1`.

**Dependency decision recorded:** `aurea-kms` now directly pins `drm-sys = "=0.8.0"` and `rustix = "=1.1.7"`, rather than relying on undeclared transitive crates. The repository currently has no committed `Cargo.lock`; therefore the workspace does not yet claim fully reproducible transitive resolution. The adapter will use only the session-owned borrowed descriptor and must check all object/property/value array lengths and pointer conversions before constructing the ioctl request.

## 8. Token and generation model

Use distinct identities for distinct purposes:

- **Device generation:** supplied by the existing `DrmDeviceLifecycle::generation()`, which advances on every successful open.
- **Output generation:** a monotonic AureaOS generation assigned by Display each time a logical output/CRTC lifecycle is created anew.
- **Submission token:** a unique opaque 64-bit value placed in atomic `user_data` and echoed by the kernel.
- **Surface generation and buffer-use ID:** owned by the Wayland surface/buffer-use domain, not by KMS.

The KMS pending table maps the opaque submission token to an immutable record containing device identity, device generation, output identity, output generation, CRTC ID, AureaOS submission sequence, framebuffer ID and the retained resource leases.

A page-flip event may mutate state only if:
- its `user_data` exactly matches one pending record;
- its CRTC ID matches that record;
- the record's device generation is still the active generation;
- the record's output generation is still the active output generation;
- the relevant output lifecycle still owns that exact submission.

Unknown, duplicate, stale, cross-output or mismatched events must not retire a framebuffer, advance current scanout or release a buffer. Preserve enough diagnostic information to recover safely.

Tokens must not be reused while any pending record or event from the corresponding device event stream could still exist. A monotonically increasing 64-bit allocator must fail closed on exhaustion rather than wrap and alias an earlier token.


## 8.1 Standalone exact-token router

`KmsTokenPageFlipRouter` is implemented in `Aurea-Platform/aurea-kms/src/page_flip.rs`. It indexes pending submissions by `KmsSubmissionToken`; the CRTC index is only an admission guard and a consistency check. Each immutable `KmsPendingSubmission` carries device generation, logical output identity, output generation, CRTC ID and AureaOS submission sequence.

The router accepts a flip completion only when the echoed nonzero 64-bit `user_data` resolves to an existing token and the event CRTC matches that record. Unknown tokens, zero tokens and CRTC mismatches leave the pending record untouched. Vblank and unknown events do not consume it. Duplicate tokens and a second pending submission for the same CRTC are rejected. Cancellation requires the exact token/CRTC pair and is documented for a confirmed teardown boundary only.

This is a standalone state primitive, not yet the active coordinator path. It stores generation identity but does not independently know which device/output generations are currently active; Display/composition must supply and validate that authority before integration. The existing `KmsPresentationCoordinator` still uses the legacy CRTC-only router and drm-rs commit path. Production presentation therefore remains disabled.

## 8.2 Active device and output generation authority

`KmsGenerationAuthority` is implemented in `Aurea-Platform/aurea-kms/src/generation.rs`. It accepts a device generation only when no prior device generation is active and the new value is strictly greater than the last activated generation. Device deactivation is rejected while any logical output remains registered.

Each logical output receives a monotonically increasing generation. Retiring an output requires its exact generation; stale retirement cannot remove a newer incarnation. Recreating the same logical output advances its generation rather than resetting it. The authority also records the active CRTC assignment.

`KmsTokenPageFlipRouter::route_validated` now validates the pending record against this authority before consuming a flip completion. Device generation, output identity, output generation and CRTC must all match. A stale or mismatched generation leaves the token pending and cannot retire a framebuffer.

`KmsPresentationCoordinator` now calls the generation authority during output registration, submission and page-flip completion. Display owns the authority and supplies it to KMS operations. The remaining integration requirement is to bind authority activation/deactivation to the actual session-backed device-open and fully-drained device-close lifecycle in the desktop composition root.

## 9. Output removal and device reactivation

Output removal is not proof that its pending page-flip event has disappeared. Removing an output route must not erase the pending submission record or release its framebuffer lease.

The Display/KMS teardown sequence must:
1. Stop creating new submissions for the output generation.
2. Retain all pending/current framebuffer and backing-allocation ownership.
3. Establish scanout disable through a confirmed KMS operation.
4. Resolve every accepted pending submission by its exact event token, or use a documented device teardown boundary that makes the old event stream permanently unreachable.
5. Retire current/pending framebuffer guards only after scanout and all other consumers have released them.
6. Mark the output generation retired.
7. Permit a new output generation to use the CRTC only after the prior generation has no outstanding KMS ownership or event route.

A device generation changes only after the previous device lifecycle has completed resource teardown and the descriptor has been closed. The existing `DrmDeviceLifecycle` resource counts are a gate for device close; they do not themselves prove that an individual page flip completed.

## 10. Relationship to framebuffer ownership

The event token identifies the presentation completion. It does not itself destroy a framebuffer.

After a matching completion, KMS may identify a prior framebuffer as no longer scanned out. Display still owns the concrete `KmsFramebuffer` or `KmsPlanarFramebuffer` guard and must successfully destroy the DRM framebuffer registration before returning the backing allocation. Renderer and Wayland buffer-use leases are independent and must also be complete before client release.

## 11. Required implementation sequence

1. [Implemented] Introduce the opaque submission-token type and non-wrapping allocator.
2. [Implemented] Retain a canonical AureaOS atomic property request through TEST_ONLY validation.
3. [Implemented, not yet integrated] Implement the Rust atomic ioctl path that writes `user_data`, preserving the validated property-write representation.
4. [Implemented, not yet integrated] Implement a bounded, validated raw DRM event decoder that preserves `user_data`.
5. [Implemented at KMS service boundary] Replace CRTC-only event correlation with token-based lookup, output lifecycle prevalidation and active device/output generation checks.
6. [Implemented at KMS service boundary] Require active generation authority for output registration, submission and completion; lifecycle activation/deactivation still needs composition-root wiring.
7. Integrate exact completion and retirement with concrete Display framebuffer guards and ensure the DRM event source is removed/quiesced before descriptor close or reuse.
8. Connect KMS completion leases to Wayland buffer-use records.

Do not enable asynchronous production presentation until all seven steps are implemented and reviewed. No real-monitor testing is authorized by this architecture document.

## 12. Related contracts

- [Wayland Surface Lifecycle and Buffer Ownership](AUREA-WAYLAND-SURFACE-LIFECYCLE-AND-BUFFER-OWNERSHIP.md)
- [Wayland Surface to KMS Handoff](AUREA-WAYLAND-SURFACE-TO-KMS-HANDOFF.md)
- [Display DRM/KMS Resource Ownership and Teardown](AURORA/29-DISPLAY-DRM-KMS-RESOURCE-OWNERSHIP.md)
- [Native Scene and Display Presentation](AUREA-NATIVE-SCENE-AND-DISPLAY-PRESENTATION.md)


Use distinct identities for distinct purposes:

- **Device generation:** supplied by the existing `DrmDeviceLifecycle::generation()`, which advances on every successful open.
- **Output generation:** a monotonic AureaOS generation assigned by Display each time a logical output/CRTC lifecycle is created anew.
- **Submission token:** a unique opaque 64-bit value placed in atomic `user_data` and echoed by the kernel.
- **Surface generation and buffer-use ID:** owned by the Wayland surface/buffer-use domain, not by KMS.

The KMS pending table maps the opaque submission token to an immutable record containing device identity, device generation, output identity, output generation, CRTC ID, AureaOS submission sequence, framebuffer ID and the retained resource leases.

A page-flip event may mutate state only if:
- its `user_data` exactly matches one pending record;
- its CRTC ID matches that record;
- the record's device generation is still the active generation;
- the record's output generation is still the active output generation;
- the relevant output lifecycle still owns that exact submission.

Unknown, duplicate, stale, cross-output or mismatched events must not retire a framebuffer, advance current scanout or release a buffer. Preserve enough diagnostic information to recover safely.

Tokens must not be reused while any pending record or event from the corresponding device event stream could still exist. A monotonically increasing 64-bit allocator must fail closed on exhaustion rather than wrap and alias an earlier token.

## 9. Output removal and device reactivation

Output removal is not proof that its pending page-flip event has disappeared. Removing an output route must not erase the pending submission record or release its framebuffer lease.

The Display/KMS teardown sequence must:
1. Stop creating new submissions for the output generation.
2. Retain all pending/current framebuffer and backing-allocation ownership.
3. Establish scanout disable through a confirmed KMS operation.
4. Resolve every accepted pending submission by its exact event token, or use a documented device teardown boundary that makes the old event stream permanently unreachable.
5. Retire current/pending framebuffer guards only after scanout and all other consumers have released them.
6. Mark the output generation retired.
7. Permit a new output generation to use the CRTC only after the prior generation has no outstanding KMS ownership or event route.

A device generation changes only after the previous device lifecycle has completed resource teardown and the descriptor has been closed. The existing `DrmDeviceLifecycle` resource counts are a gate for device close; they do not themselves prove that an individual page flip completed.

## 10. Relationship to framebuffer ownership

The event token identifies the presentation completion. It does not itself destroy a framebuffer.

After a matching completion, KMS may identify a prior framebuffer as no longer scanned out. Display still owns the concrete `KmsFramebuffer` or `KmsPlanarFramebuffer` guard and must successfully destroy the DRM framebuffer registration before returning the backing allocation. Renderer and Wayland buffer-use leases are independent and must also be complete before client release.

## 11. Required implementation sequence

1. [Implemented] Introduce the opaque submission-token type and non-wrapping allocator.
2. [Implemented] Retain a canonical AureaOS atomic property request through TEST_ONLY validation.
3. Implement and review the Rust atomic ioctl path that writes `user_data`, preserving the existing validated property-write representation.
4. Implement and review a bounded, validated raw DRM event decoder that preserves `user_data`.
5. [Coordinator implemented at KMS boundary] Replace CRTC-only event correlation with token-based lookup, output lifecycle prevalidation and active device/output generation checks. The coordinator reserves the exact token and framebuffer sequence before the ioctl on the serialized owner thread, cancels both only on ioctl rejection, and consumes a flip event only after all identities agree.
6. [Generation authority implemented] Display output-generation ownership and generation checks are available and are required by coordinator registration, submission and completion.
7. Integrate exact completion and retirement with concrete framebuffer guards.
8. Connect KMS completion leases to Wayland buffer-use records.

Do not enable asynchronous production presentation until all seven steps are implemented and reviewed. No real-monitor testing is authorized by this architecture document.

## 12. Related contracts

- [Wayland Surface Lifecycle and Buffer Ownership](AUREA-WAYLAND-SURFACE-LIFECYCLE-AND-BUFFER-OWNERSHIP.md)
- [Wayland Surface to KMS Handoff](AUREA-WAYLAND-SURFACE-TO-KMS-HANDOFF.md)
- [Display DRM/KMS Resource Ownership and Teardown](AURORA/29-DISPLAY-DRM-KMS-RESOURCE-OWNERSHIP.md)
- [Native Scene and Display Presentation](AUREA-NATIVE-SCENE-AND-DISPLAY-PRESENTATION.md)


## 13. Display generation owner

The Display-owned activation, output identity, retirement and deactivation contract for `KmsGenerationAuthority` is defined in [Display Ownership of KMS Device and Output Generations](AUREA-DISPLAY-KMS-GENERATION-OWNERSHIP.md).


## 14. KMS service module ownership

The KMS crate is organized by service domain rather than concentrating the
presentation path in flat source files:

```text
aurea-kms/src/
├── manager/
│   ├── mod.rs
│   └── kms.rs
├── presentation/
│   ├── mod.rs
│   ├── coordinator.rs
│   └── output.rs
├── events/
│   ├── mod.rs
│   ├── kernel.rs
│   ├── router.rs
│   └── token.rs
└── generation/
    ├── mod.rs
    └── authority.rs
```

`KmsManager` is the public service owner and delegates presentation
operations to its internal presentation coordinator. The presentation module
owns per-output frame sequencing and framebuffer lifecycle state. The events
module owns kernel event decoding, token allocation and exact completion
routing. The generation module defines the device/output generation authority
contract; its live authority remains owned by Display and is supplied to KMS
operations rather than being duplicated inside `KmsManager`.

New KMS responsibilities must be added as focused modules under their domain
folder and coordinated by the service manager. Do not grow a single
`presentation.rs` or create a universal manager that takes ownership away
from Display, Session, Renderer or Wayland.


### Atomic request domain

Atomic request handling is separated into focused modules:

```text
atomic/
├── mod.rs
├── request.rs
├── modeset.rs
├── properties.rs
├── validation.rs
└── linux_uapi.rs
```

- `request.rs` owns canonical property writes, duplicate detection and
  deterministic ordering.
- `modeset.rs` translates an explicitly selected mode and the resolved
  connector/CRTC/plane properties into writes.
- `properties.rs` resolves exact mutable atomic properties from the current
  DRM object catalog.
- `validation.rs` owns TEST_ONLY validation and the immutable
  `ValidatedAtomicRequest` value.
- `linux_uapi.rs` is the narrow Rust-native ioctl boundary that submits the
  validated canonical writes with the kernel-echoed submission token.

The former flat atomic source files have been removed. The crate root exposes
the public atomic API through `atomic/mod.rs`; implementation details remain
inside the domain folder.


### DRM resource inventory domain

Read-only DRM discovery and capability inspection now live in a dedicated
resource domain:

```text
resources/
├── mod.rs
├── discovery.rs
├── properties.rs
├── routing.rs
└── plane.rs
```

- `discovery.rs` captures connector, CRTC and plane inventories from the
  current descriptor and preserves handles from that same resource scan.
- `properties.rs` reads per-object property catalogs and connector EDID
  identity blobs.
- `routing.rs` records encoder-to-CRTC compatibility without selecting or
  mutating a route.
- `plane.rs` reads pixel formats and parses explicit IN_FORMATS
  format/modifier capabilities.

The domain is observational only. Route allocation remains in the routing
policy module, and no resource scan performs a modeset, opens a DRM device,
or changes kernel state. The previous monolithic `linux_resources.rs` has
been removed; the public API is exported through `resources/mod.rs`.


### Device and memory ownership domains

The device and allocation code is separated from resource discovery and
presentation policy:

```text
device/
├── mod.rs
├── descriptor.rs
├── sysfs.rs
└── lifecycle.rs

memory/
├── mod.rs
├── gbm.rs
├── framebuffer.rs
└── mode_blob.rs
```

- `device/descriptor.rs` wraps only a descriptor acquired by Aurea Session;
  it never opens a DRM node.
- `device/sysfs.rs` resolves canonical connector paths from the descriptor's
  device identity and kernel connector ID.
- `device/lifecycle.rs` records dependent resource ownership and prevents
  device close while any consumer remains registered.
- `memory/gbm.rs` owns GBM device instances created from Session-authorized
  descriptor duplicates.
- `memory/framebuffer.rs` owns DRM framebuffer registration together with
  the backing allocation.
- `memory/mode_blob.rs` owns mode property blobs until KMS has detached the
  corresponding MODE_ID.

The KMS manager coordinates service operations; it does not take over the
underlying Session descriptor authority, Display topology ownership, or
renderer ownership. These boundaries remain explicit.


## 15. Multi-CRTC atomic commit completion contract

The Linux DRM atomic UAPI delivers one `DRM_EVENT_FLIP_COMPLETE` event
for each CRTC included in an atomic commit submitted with
`DRM_MODE_PAGE_FLIP_EVENT`. Every event from that one ioctl carries the
same 64-bit `user_data` value, while its event payload identifies the
individual CRTC. The CRTC set is determined by the atomic state: a CRTC is
included when one of its properties is changed or when a connector/plane
property links an object to it through `CRTC_ID`.

A multi-output Display transition must therefore be represented as one
device-scoped atomic submission with:
- one unique opaque submission token shared by every event from that ioctl;
- an immutable expected-CRTC set derived from the exact canonical request
  and validated against the transition plan;
- one completion record per expected CRTC, each cross-checked against the
  active device generation, output generation, CRTC identity and that
  output's reserved framebuffer/lifecycle state;
- an aggregate completion state that becomes confirmed only after every
  expected CRTC event has been accepted exactly once.

The current single-output `KmsTokenPageFlipRouter` contract cannot be reused
unchanged for this operation: it maps one token to one
`KmsPendingSubmission` and rejects a second pending CRTC/token association.
Do not register the same token repeatedly as if it were several independent
submissions, and do not allocate unrelated tokens for events which the kernel
will all report with the same `user_data`. The multi-CRTC path needs a
transaction-level pending record and per-CRTC completion membership, while
the existing single-output path remains unchanged.

A repeated event for an already completed CRTC, an event for a CRTC outside
the expected set, a stale generation, or a token mismatch must not advance
the aggregate or retire any resource. The transaction token and all
per-CRTC membership must remain reserved until the complete expected event
set has been consumed or a documented device-event-stream teardown boundary
has made further events impossible. Missing events leave the transition
unresolved and its resources retained; there is no timeout-based success.

The expected set must exclude CRTCs which are disabled both before and after
the commit: the UAPI does not permit requesting flip events for such an
inactive CRTC. A CRTC being disabled from an active state or enabled into an
active state is part of the commit's eligible event set. The exact set must
be derived from the final canonical atomic state, not guessed from the
number of Display outputs in the high-level plan.

Aggregate confirmation means every participating CRTC has reported its
completion. It does not assert that their physical vblank instants were
identical. Display may publish the new route only after aggregate
confirmation; old framebuffer, mode-blob and renderer resources remain
owned until their own retirement conditions are met. An ioctl acceptance,
TEST_ONLY success, or first CRTC event is not aggregate confirmation.

This contract defines the event semantics only. The current implementation
does not yet provide the transaction-level multi-CRTC pending record,
per-CRTC aggregation, or Display transition executor. No build, test, CI,
ISO or hardware validation was performed.


## 16. Multi-CRTC event aggregation primitive

`events/multi_crtc.rs` now provides
`KmsMultiCrtcPageFlipRouter`, separate from the existing single-output
`KmsTokenPageFlipRouter`. It admits a complete set of per-output
`KmsPendingSubmission` records under one shared nonzero token and one device
generation. Registration validates every output generation and CRTC before
mutating either pending index.

The router retains one transaction record keyed by the shared token and a
separate CRTC membership index. Each event must match the transaction token,
an expected CRTC and that CRTC's active output/device generation. A CRTC can
contribute only once. The returned progress reports expected and completed
CRTC counts and marks aggregate completion only when the entire set has
reported. The transaction remains pending while any expected event is
missing.

The explicit cancellation API requires the caller to establish that the
device event stream has been quiesced and permanently detached. It returns
all original per-output submission records for higher-level recovery; it
does not declare scanout or framebuffer resources safe to retire.

This is an event-routing primitive only. It does not yet:
- derive the expected CRTC set from canonical atomic property writes;
- reserve each output's framebuffer lifecycle as one all-or-nothing batch;
- submit one validated multi-output atomic request;
- coordinate Display transition confirmation, publication or retirement.

The existing single-output router and `submit_frame` path remain unchanged.
No tests were added or run, and no build, CI, ISO or hardware validation was
performed.

## 17. Canonical write composition for multiple routes

`merge_atomic_property_writes` combines the already-resolved per-route property writes into one deterministic device-scoped write set. Identical writes to a shared object/property (for example a clone group's common CRTC MODE_ID and ACTIVE values) are coalesced. Different values for the same object/property are rejected before the canonical request is built.

The helper does not decide which outputs or CRTCs belong to a transaction. It does not derive page-flip event eligibility, reserve framebuffer lifecycles or perform TEST_ONLY/commit. The caller must provide complete per-route write groups from one device and continue through the existing canonical builder and validation path.

## 18. Compare validated CRTC state with the prior property snapshot

`ValidatedAtomicRequest::changed_crtc_states` compares the canonical request's exact writes for each explicitly bound CRTC `MODE_ID` and `ACTIVE` property against values observed before preparation. Bindings carry typed CRTC identity and descriptor-scoped property handles; duplicate CRTC bindings, aliased MODE_ID/ACTIVE handles and repeated writes to either bound property are rejected. The result is sorted by CRTC identity and reports previous and target values.

This is deliberately a CRTC state-difference primitive, not an expected page-flip event list. It does not account for plane FB_ID changes, connector-only route changes, kernel event eligibility, or output/framebuffer lifecycle reservations. It must not be used as the router's expected CRTC membership without the remaining scanout and transition checks. The caller must obtain prior values from the same active DRM descriptor incarnation and discard bindings on device reactivation.

## 19. Compare validated plane scanout bindings

`ValidatedAtomicRequest::changed_plane_states` compares canonical `FB_ID` and `CRTC_ID` writes against explicit per-plane snapshots from the same active DRM descriptor incarnation. Each binding carries the exact plane identity, descriptor-scoped property handles and prior framebuffer/CRTC values. Duplicate plane bindings, aliased property handles and repeated writes to either bound property are rejected. Zero target values are retained as explicit detach state rather than treated as absent data.

The result reports only scanout binding differences. It does not own framebuffer guards, reserve output lifecycles, establish which CRTC receives a page-flip event, or authorize retirement of an old framebuffer. Those responsibilities remain in the Display transition resource slot and the later device-wide submission coordinator. The caller must invalidate all property bindings and snapshots when the DRM descriptor incarnation changes.

## 20. Preflighted output lifecycle batch reservation

`frame_accepted_batch` reserves one pending framebuffer on each supplied `KmsOutputLifecycle` as a single owner-thread operation. It validates every lifecycle first (connected state, no pending frame, and sequence capacity) before mutating the first one. The caller must retain exclusive mutable access to the complete set for the duration of the operation. A rejected preflight leaves every lifecycle unchanged.

This primitive establishes only the in-memory per-output frame reservations. It does not register the shared multi-CRTC token, validate the complete device/output generation set, submit an atomic ioctl, or coordinate rollback across those owners. Those steps must be integrated by the device-scoped presentation coordinator before multi-output atomic commits are enabled. A single logical output entry is required per physical CRTC; clone connectors sharing one CRTC must not create duplicate lifecycle reservations.

## 21. Coordinator-owned multi-CRTC reservation and completion

`KmsPresentationCoordinator::reserve_frame_batch` now preflights a complete set of logical output lifecycle reservations against one active device generation and one `ValidatedAtomicRequest`. Each entry identifies one output generation, scanout plane, FB_ID property and target framebuffer. Output IDs, physical CRTC IDs and planes must be unique in the batch; this models one presentation lifecycle per physical CRTC and deliberately does not fan out clone connectors as separate event submissions.

After preflight, the coordinator allocates one shared token, reserves every output lifecycle, validates the resulting generation tuples, and registers the complete CRTC set with `KmsMultiCrtcPageFlipRouter`. If any in-memory admission step fails, the newly created lifecycle reservations are rolled back before returning. `submit_reserved_frame_batch` accepts only a token with a matching unsubmitted router reservation, submits the exact validated atomic request using that token, and marks the transaction submitted only after ioctl success. An ioctl rejection cancels the unsubmitted route and rolls back its lifecycle reservations.

`multi_crtc_page_flip_completed` validates the event token, CRTC-to-output pending association and active generation before routing the event. It advances only the matching output lifecycle; the multi-CRTC router retains the aggregate transaction until every expected CRTC event has arrived. The router rejects completion events for a reservation that has not been marked as kernel-submitted. A reserved transaction cannot be cancelled through the pre-submit path after submission; unresolved accepted work remains owned until the event stream is torn down.

This integration is still a KMS presentation-coordinator boundary. It does not yet compose the complete Display route-transition plan, prove that the caller supplied every event-eligible CRTC affected by a full atomic request, manage clone connector fan-out, or integrate transition-slot retirement and framebuffer guard destruction. Those remain explicit Display integration work; this API must not be treated as proof that multi-output presentation is fully wired into the compositor.


## 21. Presentation-target identity boundary

The current generation authority, KmsFrameBatchEntry, KmsPendingSubmission and KmsOutputLifecycle use a logical output_id. That identity currently corresponds to a connector-backed Display output. It is not sufficient for a CRTC shared by multiple clone connectors: the event stream has one physical CRTC completion, while the connector registry has multiple physical monitor identities.

The next presentation integration must move KMS lifecycle identity to an opaque Display-issued presentation-target ID. The target ID identifies one scanout owner within one active DRM device generation; its own monotonically increasing target generation distinguishes retirement and recreation. It is not a connector ID, CRTC number, clone-group label, or a connector output ID. The active device generation remains an independent required component of every validation.

The following KMS records and operations must use the same target identity consistently:
- generation authority registration, lookup, validation and retirement;
- KmsFrameBatchEntry reservation and rollback;
- KmsPendingSubmission token records and exact page-flip completion;
- presentation lifecycle lookup, pending-token ownership and disconnect;
- framebuffer retirement records returned after scanout detach.

Display remains responsible for mapping one or more connector-backed DisplayOutputId values to exactly one target. KMS must not infer clone membership from connector IDs or clone-group labels. A normal one-connector route maps to one target; every connector in a clone group maps to the same target and therefore the same pending token and framebuffer lifecycle.

The migration must be atomic at the API boundary: no transaction may mix connector output IDs and presentation-target IDs in one generation set, frame batch, event router or retirement operation. Existing single-output callers can be adapted by Display's explicit one-to-one mapping; they must not retain a parallel KMS lifecycle keyed by the connector after the target path becomes authoritative.

The implementation sequence is:
1. Introduce the opaque target identity and target-generation authority in the KMS/Display shared contract without changing connector identity.
2. Add Display's validated connector-to-target membership relation and reverse membership lookup, committed with the topology transition.
3. Migrate KMS registration, batch reservation, event correlation and retirement to target identity as one coherent path.
4. Only then enable multi-connector clone presentation and remove the temporary clone-group rejection.
5. Preserve the existing fail-closed behavior until every stage is integrated.

This section defines the migration boundary. The current KMS coordinator still uses connector-backed output IDs and does not yet implement presentation-target ownership.


## 22. Opaque presentation-target identity and generation authority foundation

`aurea-kms` now exports `KmsPresentationTargetId`, an opaque nonzero 128-bit identity intended to be allocated by Display after complete route validation. The KMS generation authority now has a separate active-target registry and monotonic generation history, independent from connector-backed output generations.

Target registration is batch-validated before mutation. It rejects duplicate target IDs, already-active targets and any attempt to assign more than one active presentation target to the same physical CRTC. Target retirement requires the exact active target generation. Device deactivation is blocked while any presentation target remains active.

This is only the identity and generation-authority foundation. `KmsFrameBatchEntry`, `KmsPendingSubmission`, the presentation coordinator, framebuffer retirement and existing event validation still use connector-backed output IDs. Display does not yet allocate targets or publish connector-to-target membership. No clone-group route is enabled by this change; the existing fail-closed rejection remains in force. No build, test, CI, ISO or hardware validation was performed.

## 23. Presentation coordinator module boundaries

The former 888-line `presentation/coordinator.rs` has been replaced by the
`presentation/coordinator/` module directory. The coordinator's state and
shared identity/error types remain in `mod.rs`; its operations are separated
by lifecycle responsibility:

- `registration.rs`: output admission, batch validation and rollback.
- `submission.rs`: single-CRTC submission and multi-CRTC reservation/submission.
- `completion.rs`: exact-token single- and multi-CRTC event completion.
- `teardown.rs`: event-stream route drain, confirmed-scanout disconnect and
  ownership counters.
- `../target_state.rs`: physical-target lifecycle and pending-token state,
  retained as its own focused module.

The split preserves one coordinator state owner; it does not duplicate
presentation maps or move ownership into the manager. The public
`presentation/mod.rs` continues to expose the same coordinator API to
`KmsManager`. This was a structural refactor only; no tests or builds were
run.

### Single-CRTC teardown drain

The single-CRTC token router now exposes a stable pending-submission snapshot and a drain operation that is callable only by its owner after the DRM event stream has been permanently detached. The presentation coordinator validates every pending record against its current output generation, presentation target, CRTC and target lifecycle before draining any token. Only after the complete validation pass does it clear the router indexes and each matching target's pending-token marker. The KMS manager and Display runtime expose this operation separately from the existing multi-CRTC drain, and Desktop teardown invokes both after unregistering the Calloop DRM source.

This drain is not a page-flip completion and does not prove that scanout is disabled. It does not release framebuffer guards, disconnect outputs or retire output generations. Those still require the confirmed scanout-disable and framebuffer-retirement sequence. A failed validation leaves the pending token table intact and causes teardown to fail closed.

## DRM event descriptor loss and readiness races — 30 December 2026

The raw event reader now distinguishes four outcomes:

- WouldBlock (EAGAIN/EWOULDBLOCK) is an ordinary readiness race on the required nonblocking descriptor. It returns an empty event batch and does not tear down the compositor.
- DeviceUnavailable covers the kernel's ENODEV, ENXIO and EIO read failures. Desktop surfaces this as io::ErrorKind::NotConnected, causing the existing compositor dispatch-failure and owner-thread teardown/recovery path to run.
- End-of-file is also surfaced as NotConnected; a DRM event descriptor that has reached EOF is not treated as an empty healthy stream.
- Other read failures and malformed event batches remain errors and are never silently discarded.

This classification prevents a stale readiness notification from being mistaken for device loss, while making common disconnected-device failures explicit at the Desktop boundary.

A lost DRM event stream is **not** evidence that scanout was disabled. The failure path unregisters the source, drains token-router bookkeeping only under the existing event-stream-detached proof, and retains framebuffer/mode/GBM ownership. If the device no longer accepts framebuffer destruction, teardown remains blocked with the exact owner retained; no framebuffer is released merely because its descriptor became unavailable.

This is not yet a udev hotplug monitor and does not promise detection when a physical removal produces no readable/error readiness on the DRM descriptor. Device reappearance remains a separate discovery/admission operation and must receive a newly Session-admitted descriptor and a new device generation. No tests or builds were run.
