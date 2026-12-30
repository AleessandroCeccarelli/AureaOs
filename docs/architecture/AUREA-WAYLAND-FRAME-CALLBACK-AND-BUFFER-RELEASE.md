<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Wayland Frame Callback and Buffer Release Contract

**Status:** implementation contract. This document defines ownership and transitions; it does not claim that frame callbacks or buffer release are implemented.

## 1. Separate protocol signals

`wl_callback.done(serial)` reports completion of a frame requested through `wl_surface.frame`. `wl_buffer.release` reports that a buffer use is safe for the client to reuse. They are independent signals with different completion conditions. A callback completion must never be used as evidence that a buffer is no longer read by the renderer or scanned out by KMS.

## 2. Frame callback ownership

- `aurea-wayland` owns callback resources, client identity, pending callback registrations and association with committed surface generations.
- A `wl_surface.frame` request creates a client-owned `WlCallback` resource and stages it for the next applicable commit of that exact `WaylandSurfaceId`.
- The commit transaction must associate all pending callbacks with the generation it creates. If generation creation fails, pending callbacks remain pending.
- A synchronized subsurface commit retains its callback batch with the cached snapshot. The batch is not eligible for completion until the synchronization boundary releases that snapshot.
- If synchronized content commits are coalesced, callback resources from each included commit remain individually accounted for; coalescing content must not silently discard callbacks.
- Only the frame scheduling/presentation owner may declare a frame complete. It returns an immutable completion record identifying the exact surface identity, callback-origin generation, visible presentation generation and callback data.
- The Wayland owner thread validates both generations, forwards the presentation owner's `callback_data` unchanged through `wl_callback.done(callback_data)` once per live callback and retires the callback resources. A synchronized subtree may coalesce multiple callback-origin generations into one visible presentation generation; each callback batch remains separately identifiable but can complete against that same presented snapshot. `callback_data` is request-specific protocol data, not a Wayland object serial; AureaOS must not fabricate it.
- `wl_callback` has no client-to-server destructor request, so disposing the client-side proxy is not a server-observable cancellation boundary. The owner retains the registration until its batch completes or the owning surface/client is torn down; completion checks resource liveness before sending `done`. Surface/client teardown removes pending protocol registrations, and stale completion records must not target dead or newly reused resources.

Callback queues and per-client pending registrations must be bounded. Internal correlation uses backend resource identity and generation, never client-supplied numeric object IDs.

## 3. Buffer-use ownership

A `WlBuffer` reference in a surface snapshot is only a protocol-resource reference. It is not a backing-storage lease, imported-image lease, GPU-read lease or KMS scanout lease.

Each committed buffer use requires a distinct identity containing at least the surface identity, committed generation, exact buffer resource and the consumer acquisitions associated with that use. Reattaching the same buffer in a later generation creates a separately accounted use.

- The renderer acquires a read lease before accessing the imported representation and reports completion only after the relevant GPU read has completed.
- Display/KMS retains a scanout lease through pending and active scanout and reports completion only when the matching output transition proves that the buffer is no longer scanned out.
- A use becomes releasable only after every consumer recorded for that use has completed or has been explicitly cancelled through teardown that proves no further access is possible.
- The Wayland owner thread emits `wl_buffer.release` only after the use's release condition is satisfied, and only once for that use.

Never release because a buffer was replaced, detached, destroyed at protocol level, removed from a map, or because a surface/client disconnected. A timeout, callback `done`, renderer error or unmatched page-flip event is not proof of safe reuse. Preserve unresolved leases until a verified completion or cancellation path exists.

### Access closure is separate from lease completion

A BufferUse must not become releasable merely because its currently recorded lease count reaches zero. While the use remains open, another consumer may still acquire a lease. The owner responsible for scheduling access must first close the use to new acquisitions, then wait for all existing leases to complete or be cancelled with proof.

The states are:

`Open -> Closing -> Quiescent`

- `Open`: acquisitions are permitted.
- `Closing`: acquisitions are rejected; already-issued leases remain outstanding.
- `Quiescent`: the use is closed and has no outstanding leases.

This access lifecycle is independent of whether the surface snapshot still has the same `WlBuffer` attached. The protocol reference may remain attached after its backing storage has been released for reuse, but the completed BufferUse must never be reacquired. If the compositor later needs the client's content again, it needs a new committed attachment/use cycle or an independently owned copy.

The resource-level coordinator aggregates all BufferUses for the exact `WlBuffer` object across surfaces. A release event is eligible only when every use in that release cycle is quiescent. Registration of a new use and emission of a release event are serialized by the Wayland owner thread. A prepared use must reserve resource-level participation before the associated snapshot is published; dropping an unpublished preparation rolls that reservation back. A later use of the same live resource begins a new release cycle and must not be suppressed by a permanent one-shot flag.

## 4. Modular implementation boundaries

Keep the implementation split into focused modules rather than adding these state machines to `core/surface.rs` or creating a monolithic lifecycle manager:

| Responsibility | Ownership |
|---|---|
| Callback resource data and client identity | Wayland callback resource module |
| Pending callback queue | Per-surface callback manager |
| Callback batch associated with a commit generation | Surface commit transaction/snapshot |
| Frame completion identity and validation | Wayland frame-completion coordinator |
| Buffer-use identity | Surface buffer-use domain |
| Consumer lease acquisition/completion | Neutral buffer-use registry; renderer and KMS own their leases |
| Protocol release event | Wayland buffer-release coordinator |

A narrow coordinator may sequence these managers on the owner thread, but must not implement renderer or KMS policy. All asynchronous completions must be matched to exact generation and consumer/submission identity. Duplicate, stale, unknown and cross-client records must not retire live state.

## 5. Required implementation sequence

1. Add pending callback registration to the surface domain and initialize `WlCallback` resources through `DataInit`.
2. Extend commit transactions and synchronized cached snapshots to preserve callback batches atomically.
3. Implement a generation-scoped submission/completion boundary: the Wayland owner publishes `FrameSubmission` items for applicable batches through `WaylandCoreState::take_frame_submissions`; the presentation owner constructs `FrameCompletion::from_submission` only after the exact visible presentation generation completes, supplying its callback data. Never synthesize completion on commit.
4. Define buffer-use identities and consumer lease contracts without pretending renderer or KMS completion already exists.
5. Connect renderer and KMS acquisitions only when their respective owners expose exact completion identities.
6. Emit buffer release only after all consumer leases for that exact use have completed.

## 6. Current implementation boundary

The current `SurfaceCommitSnapshot` retains a strong `WlBuffer` protocol-resource reference and stores buffer attachment, offset, damage, region values and generation-scoped frame callback batches. `wl_surface.frame` now creates a client-owned `WlCallback` resource and stages it in a bounded per-surface queue; each successful commit transfers that queue into a batch tagged with the exact `WaylandSurfaceId` and committed generation. Synchronized cached commits retain earlier callback batches when content commits are coalesced. The uncommitted staging limit is 256 registrations per surface; exceeding it terminates the requesting client with `wl_display.no_memory` rather than silently dropping a callback. The frame-completion coordinator now owns applicable batches, publishes `FrameSubmission` tokens containing both callback-origin and visible presentation generations, bounds outstanding registrations to 4096 per client, rejects duplicate/stale/unknown completion identities, and sends `wl_callback.done(callback_data)` only through `WaylandCoreState::complete_frame` after the presentation owner supplies a matching completion. The current compositor runtime is still a Wayland transport/event-loop foundation without a scene renderer or frame scheduler. The submission/completion API is ready for that owner, but scheduler integration has not yet been connected, so no real presentation completion is currently produced by the compositor. There is also no buffer-use registry, renderer lease or KMS lease, and safe client buffer release is not implemented.

No renderer import, GPU synchronization, KMS scanout lease or presentation completion is introduced by this contract. The XDG and subcompositor globals remain subject to their existing publication gates. No build, test, CI, ISO or hardware verification is authorized during this architecture phase.

## 7. Related contracts

- [Wayland Surface Lifecycle and Buffer Ownership](AUREA-WAYLAND-SURFACE-LIFECYCLE-AND-BUFFER-OWNERSHIP.md)
- [Wayland Surface to KMS Handoff](AUREA-WAYLAND-SURFACE-TO-KMS-HANDOFF.md)
- [AureaOS Windowing Service](AUREA-WINDOWING.md)


## 7. Frame submission cancellation

A submission already handed to the scheduler remains cancellable until its matching presentation completion is accepted. Surface destruction and client disconnection remove the corresponding pending callback batches. For any submission previously published to the scheduler, the Wayland owner queues the exact `FrameSubmission` identity as a cancellation notice, exposed through `WaylandCoreState::take_frame_cancellations`. The scheduler must discard matching queued or in-flight work and must not report a completion for that token. Any late completion is rejected as unknown/stale; callback resources are never revived after owner teardown.

Submissions that have not yet been handed to the scheduler are removed from the ready queue without emitting cancellation notices. Uncommitted callbacks remain owned by their surface commit manager and are released when that surface/client state is torn down.
