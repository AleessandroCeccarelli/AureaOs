<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Display — Global topology coordination

**Status:** implementation boundary and ownership contract. This document does not claim that a production topology coordinator is already wired.

## 1. Purpose

Define the composition boundary that joins completed per-device discovery and KMS allocation into one global monitor topology, while preserving the existing per-device Display/KMS owners.

The global topology is not a DRM device manager. It does not open device nodes, own Session descriptors, allocate KMS routes, submit atomic requests, allocate framebuffers, or dispatch kernel events.

## 2. Ownership

### Global topology owner

Exactly one composition-owned global topology owner is responsible for:

- the single `DisplayOutputRegistry` shared across all managed DRM devices;
- resolving physical monitor identity across GPUs;
- preparing one immutable global `DisplayRouteTransitionPlan` from a complete topology input;
- deriving device-scoped plans from that immutable plan;
- retaining global topology revision/observation context needed to reject stale orchestration.

It must not own DRM descriptors, GBM devices, KMS managers, event-source registrations, mode blobs, framebuffer guards, or per-device transition slots.

### Per-device Display owner

Each admitted DRM device retains its own:

- `DisplayDeviceRuntime` and device generation authority;
- KMS manager and pending presentation state;
- per-device transition slot;
- framebuffer registry and active mode owner;
- concrete resource guards and retirement queues.

A per-device owner receives only the plan scoped to its exact `DrmDeviceIdentity`. It cannot independently reconcile physical identity against the global registry.

### Session and compositor

Session remains the sole authority for opening and closing DRM device registrations. The compositor worker remains the sole owner thread for the Calloop event loop and its source registrations. Neither responsibility moves into the topology owner.

## 3. Input and planning pipeline

The global pass consumes only complete, successful per-device results:

1. Session admits a DRM device and provides the descriptor to its per-device Display owner.
2. `discover_display_device` produces a read-only `DisplayDeviceDiscoverySnapshot`.
3. KMS routing policy produces a `DisplayDeviceKmsAllocation` for the same device identity and snapshot.
4. `DisplayTopologyInput::from_discovery_allocations` joins all completed snapshots and allocations.
5. `DisplayRouteTransitionPlan::prepare` reconciles the complete input against the one global `DisplayOutputRegistry`.
6. `for_device` derives one immutable plan per affected active device.
7. Each per-device transition slot admits its own scoped plan.

No global plan may be prepared from a partial set of active-device observations. A failed scan or allocation must not be interpreted as a disconnected monitor or a removal.

## 4. Mode-selection prerequisite

Discovery deliberately does not choose a display timing. Its
`route_candidate` adapter requires the caller to supply a
`DrmDisplayMode`, and `allocate_connector_routes` allocates only the
encoder/CRTC route for that already-selected mode.

Before the global snapshot pipeline can be driven automatically, AureaOS must
define the owner and policy for selecting a mode from each connector's
advertised timings. That policy must account for the requested desktop mode,
monitor capabilities, preferred timing, refresh-rate constraints and explicit
user configuration. It must not silently choose an arbitrary first timing.
The policy should produce a typed selection result or an explicit unresolved
reason when no acceptable mode can be selected.

This is separate from the renderer's scanout-format/modifier negotiation and
plane allocation. Neither mode selection nor renderer capability negotiation
belongs in the global identity registry or in the per-device event callback.

## 5. Transaction and publication boundary

Topology planning is read-only. It does not publish outputs and does not imply that a route is active.

For each device, the later transition pipeline remains:

`Planned -> Prepared -> Submitted -> Confirmed -> Published -> ResourcesCommitted -> Retiring -> Completed`

The output registry's existing batch registration and update operations remain the only publication boundary. The published framebuffer/mode ownership transaction remains per-device and must complete before retirement. The global coordinator must not reproduce those resource-owner internals.

A multi-device topology update is not automatically one cross-device kernel transaction. The orchestrator must retain per-device outcomes and must not report global convergence while any affected device remains unresolved or has not reached its required publication boundary. Cross-device rollback semantics are a separate decision and must not be implied by the existence of a global plan.

## 6. Snapshot and stale-plan rules

- Every input set must contain one complete observation for every device considered active by the composition owner.
- Device identity is checked at every join; connector IDs are never treated as globally unique.
- Discovery snapshots and KMS allocation results must refer to the same device incarnation.
- A global plan is immutable once derived. It is not silently amended while per-device transitions are being admitted.
- A newer observation arriving while a plan is in flight is queued for a later reconciliation pass; it must not mutate the active plan.
- Physical identity ambiguity, missing EDID/path evidence, or missing CRTC assignment remains unresolved. It must not be converted into a guessed route or a removal.
- Removal is actionable only after a complete observation establishes absence and the affected device completes its own scanout disable and retirement sequence.

## 7. Modular implementation boundaries

Keep implementation split by responsibility:

- global topology owner: registry lifetime and global plan creation;
- snapshot assembly: complete per-device discovery/allocation collection;
- plan distribution: device scoping and stale-plan checks;
- per-device transition driver: preparation, submission, confirmation and publication;
- recovery/retirement: explicit resource ownership after failures.

Do not create a universal Display manager, a second device inventory, a second route allocator, or a monolithic topology file. Reuse the existing `aurea-display` contracts.

## 8. Current implementation status

The platform primitives listed in sections 3 and 4 already exist in `aurea-display`. Desktop currently constructs one primary `DisplayDeviceOwner` and wires its DRM event source to the compositor loop. It does not yet retain a global `DisplayOutputRegistry`, gather complete snapshots for all active devices, or drive the per-device transition pipeline.

The next code change should introduce the narrow global registry/plan owner at the Desktop composition boundary. It must not claim to implement multi-GPU discovery or live route transitions until the complete device collection and each subsequent lifecycle stage are wired.

No build, test, CI, ISO or hardware validation was performed or authorized.
