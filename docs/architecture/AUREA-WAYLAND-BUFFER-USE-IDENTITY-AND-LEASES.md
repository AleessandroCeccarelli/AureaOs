# AureaOS — Wayland Buffer Use Identity and Lease Contract

SPDX-License-Identifier: GPL-3.0-or-later

## 1. Purpose

This document defines the Wayland-owned identity and accounting boundary for committed buffer use. It is intentionally independent of renderer APIs, GPU handles, DMA-BUF import details, framebuffer IDs and KMS objects.

The contract builds on the current immutable `SurfaceCommitSnapshot`, `WaylandSurfaceId` and synchronized-subsurface promotion path. It does not claim that renderer or KMS lease integration already exists.

## 2. Two independent generations

A surface snapshot generation and a buffer attachment generation are different concepts and must never be conflated.

- **Surface generation** advances for every successfully applied surface commit. It identifies the complete committed state snapshot, including damage, offset and regions.
- **Attachment generation** advances only when an attachment transition is applied: a new non-null buffer is attached, or the current attachment is explicitly detached.

A commit with `BufferAttachmentDelta::Unchanged` advances the surface generation but preserves the attachment generation and the current attachment identity.

A synchronized child commit advances its cached snapshot generation. It does not create a consumer-visible BufferUse merely because it was cached. BufferUse creation occurs only when the final cached state is promoted to the applied/current state and an actual consumer acquires it.

## 3. BufferUse identity

A BufferUse identity must be stable, unique and independent of consumer submission identifiers.

Conceptual fields:

- exact `WaylandSurfaceId`;
- monotonically increasing attachment generation for that surface;
- exact Wayland backend object identity of the attached `WlBuffer`.

The exact resource identity prevents accidental aliasing between distinct protocol resources, including object-ID reuse across resource lifetimes. The surface and attachment generation distinguish successive attachments of the same `WlBuffer` resource to the same surface.

The surface generation is metadata for provenance and diagnostics, not the identity key. A later `Unchanged` commit must not create a new BufferUse identity.

The attachment generation must use checked advancement. Exhaustion is a hard failure of the transition; it must not wrap, alias an earlier use or partially publish a commit.

## 4. Attachment transition rules

### 4.1 Pending requests before commit

Pending attachment state is not a committed BufferUse.

- Pending Attach A followed by pending Attach B before commit: B replaces A in pending state. A was never committed and no renderer/KMS lease is created for it.
- Pending Attach followed by pending Detach before commit: the final pending delta is Detach. No consumer use is created for the superseded pending buffer.
- Pending Unchanged does not replace the current attachment.

The pending protocol reference must be retained for as long as required by the pending transaction and dropped when superseded or consumed. Dropping that reference is not itself a `wl_buffer.release` event.

### 4.2 Synchronized cached commits

A synchronized child commit is committed protocol state but is not yet applied/current state for downstream consumers.

Intermediate cached attachments that are coalesced before promotion must not receive renderer or KMS leases if they were never exposed to consumers.

At promotion, compare the previously applied attachment with the final cached attachment:

- final Attach B: create the new attachment identity for B when the applied transition is published/acquired;
- final Unchanged: preserve the existing attachment identity;
- final Detach: retire the previously applied attachment from new acquisitions, while retaining all existing consumer leases.

An intermediate cached buffer that is superseded or detached before promotion has no consumer lease to complete. Its protocol reference can be dropped when no longer retained by pending/cached state. Do not invent a renderer/KMS completion for work that was never submitted.

### 4.3 Replacing an applied attachment

Replacing or detaching an applied attachment prevents future acquisitions against that attachment after the transition is observed. It does not revoke leases already acquired by renderer, display or another consumer.

The old BufferUse remains tracked until every acquired lease reaches a valid terminal state.

## 5. Consumer leases

Each actual consumer acquisition creates a distinct lease under one BufferUse. A lease identity must be unique within its BufferUse and must carry the consumer domain and the consumer's own submission/token identity.

Initial consumer domains:

- renderer read/import access;
- display/scanout access for a specific output;
- future explicitly defined consumers, each with a separate domain and completion contract.

A consumer must reserve its bounded accounting capacity before the Wayland owner accepts the acquisition. Failure to reserve must reject the acquisition without creating an untracked access.

Lease states are conceptually:

`Acquired -> Completed`

or

`Acquired -> CancelledWithProof`

Cancellation is terminal only when the consumer's contract proves that access has ceased. A timeout, missing event, surface destruction, client disconnect, renderer error or failed KMS submission is not proof.

A lease completion must match the exact BufferUse and exact lease/submission identity. Duplicate, stale, cross-surface or mismatched completion is rejected and cannot decrement another lease.

## 6. Resource-level release aggregation

The `wl_buffer.release` event is resource-scoped and carries no BufferUse identifier. Internal BufferUse identities therefore remain distinct, while release eligibility is aggregated across every outstanding use of the exact `WlBuffer` resource.

The Wayland owner thread is the only component allowed to emit the protocol event.

A release may be emitted only when no consumer lease still permits access to the backing storage for that resource and the resource's release state is eligible under the protocol lifecycle. The implementation must not emit a release while another surface, output or consumer still uses the same resource.

The release coordinator must not use a permanent one-shot boolean on the resource: a resource may participate in later attachment/use cycles. It must track outstanding uses and the release eligibility of each cycle, serialize event emission with new acquisitions, and avoid duplicate events for one completed cycle.

Destroying the `wl_buffer` protocol object is not a release event. Resource destruction removes protocol reachability but cannot invalidate backing storage still retained by outstanding consumer leases.

### Quiescence handoff to resource release

The BufferUse registry records each transition to quiescence once and exposes the exact `BufferUseId` values through an owner-thread pending queue. The coordinator closes each resource participation first; only after that succeeds does the registry acknowledge and remove the queue item. A failed close therefore cannot silently lose the handoff. A failed protocol event send leaves the resource cycle closed but pending for a later retry. This handoff is deliberately separate from protocol event emission: one quiescent identity proves only that one use closed access and has no outstanding leases, not that the resource-level release cycle is complete. A retired quiescent record keeps its accounting reservation until the resource coordinator accepts the close transition; this bounds undrained handoff work by the existing BufferUse capacity. A still-current attachment remains addressable after its identity is transferred, but it cannot accept another lease. The resource-release coordinator aggregates all transferred/current uses for the exact `WlBuffer` before emitting `wl_buffer.release`.

## 7. Copy rendering versus direct scanout

A CPU copy of SHM pixels completes the source-buffer read when the copy operation has actually finished. If downstream rendering uses only AureaOS-owned copied pixels, the original client buffer does not need to remain leased through KMS scanout of the separate output buffer.

A renderer/GPU path that samples the client buffer must retain its read lease until the graphics API's synchronization contract proves the relevant read has completed.

Direct scanout retains a lease on the client buffer through pending and active scanout. Retirement requires the matching output transition/completion to prove that the exact buffer is no longer scanned out.

These paths must not be collapsed into one generic frame-complete flag.

## 8. Bounded accounting and failure policy

Accounting is required at three levels:

- per client: bounds one client's retained BufferUse and lease records;
- global: bounds total records across all clients;
- per BufferUse: bounds consumer leases for one use.

The numeric limits must be selected from the real architecture and expected consumer fan-out, not guessed here. Each accepted record owns an RAII reservation released only when that record reaches a valid terminal state and is removed.

Reservation must happen before accepting a new BufferUse or lease. For an attachment transition, prepare the BufferUse record and reserve its capacity before publishing the new applicable snapshot; if snapshot construction or publication is abandoned, dropping the prepared record returns the reservation. Only after publication succeeds may the previous use be retired. If capacity is unavailable, the owner must apply an explicit backpressure or protocol-failure policy while preserving ownership; it must never publish an access and then omit its accounting record.

Unresolved leases survive surface destruction and client disconnect. Cleanup is permitted only after a consumer reports completion or a documented teardown/recovery path proves that access has ceased.

## 9. Module boundaries

The initial Wayland-owned module is deliberately small and single-purpose:

- `core/buffer_use/identity.rs`: stable BufferUse and lease identity value types;
- `core/buffer_use/record.rs`: one BufferUse's attachment provenance and outstanding lease state;
- `core/buffer_use/accounting.rs`: RAII accounting reservations and bounded counters;
- `core/buffer_use/registry.rs`: owner-thread lookup, acquisition, completion and retirement coordination;
- `core/buffer_use/mod.rs`: module boundary and narrowly exported types.

If resource-scoped release aggregation requires a separate state machine, it belongs in a dedicated `resource_release/` submodule rather than being folded into a large registry file.

The Wayland service owns protocol identity and release-event emission. Renderer and Display/KMS own their concrete resources and report exact completion through neutral tokens. This module must not import or duplicate EGL, GBM, DRM framebuffer or KMS object ownership.

### Resource-release coordinator implementation boundary

The initial `core/resource_release/` domain now contains a resource-cycle identity and an owner-thread registry. It reserves each exact `BufferUseId` against the active cycle for its exact `WlBuffer`, supports explicit publication or rollback of prepared participation, accepts closure only for a published use, and emits `wl_buffer.release` only when every participation in that cycle is closed. A live-resource send failure leaves the cycle pending for retry; a dead protocol resource is not sent an event. New participation joins the active cycle until its release is actually sent, preventing a ready-but-not-yet-emitted cycle from racing a new attachment.

The coordinator is now connected to both ordinary applicable commits and synchronized cached-snapshot promotion. For a newly attached buffer, the resource participation is reserved after the BufferUse preparation and before snapshot publication; it is published only after the snapshot and BufferUse transition publish. If the surface snapshot publication is abandoned, the resource reservation is rolled back. Detach, replacement, surface destruction and client disconnection transfer newly quiescent uses into the resource coordinator, which emits the event only after the full resource cycle closes.

This is still not the complete renderer/KMS release path. Wayland now exposes an opaque, non-cloneable `BufferUseLease` token and owner-thread `acquire_buffer_use`, `complete_buffer_use` and `process_buffer_use_releases` operations. Acquisition is scoped to the exact current surface attachment generation; completion consumes the token and is checked against its recorded consumer domain. These are neutral lifecycle APIs only: no renderer or Display/KMS production consumer is currently wired to call them, and an attached current use remains open until an explicit access-closure owner closes it. Consequently, the implementation does not yet claim to release buffers after GPU reads or scanout. Consumer integrations must provide real completion and access-closure evidence before broader release behavior is enabled.

## 10. Implementation order

1. Add identity value types, including distinct surface and attachment generations.
2. Add lease records and transition validation without connecting external consumers.
3. Add per-client, global and per-use accounting reservations.
4. Add pre-publication BufferUse preparation and owner-thread publication, including rollback by dropping an uncommitted reservation.
5. Integrate attachment transitions at the actual applied/current commit boundary, including synchronized cached promotion.
6. Add resource-scoped release aggregation and protocol event emission.
7. Only then define renderer and Display/KMS acquisition adapters against their existing ownership contracts.

No build, test campaign, ISO creation or hardware verification is part of this architecture step.
