# AureaOS KMS Presentation Target Ownership

## Status

Architecture contract for the migration from connector-backed output IDs to
Display-issued presentation target IDs. This document does not authorize
production presentation, clone-group activation, hardware testing, or test
campaigns during the migration.

## 1. Identity boundaries

AureaOS keeps these identities distinct:

- `DrmDeviceIdentity` and device generation identify one session-owned DRM
  device lifecycle.
- `DisplayOutputId` and output generation identify one logical monitor/output
  registration. They remain Display-owned.
- `KmsPresentationTargetId` and presentation-target generation identify one
  physical scanout/presentation lifecycle. Display issues the ID after route
  validation; KMS owns its presentation lifecycle.
- Connector, encoder, CRTC, plane, and framebuffer IDs are kernel-resource
  identities. They are never substitutes for AureaOS logical identities.
- `KmsSubmissionToken` identifies one accepted atomic submission/event
  correlation. It is not an output or target identity.
- Surface generation, buffer-use identity, renderer completion, and client
  release remain owned by their respective compositor/Wayland/renderer domains.

A target may eventually have multiple Display outputs as members (for example,
a validated clone group), but those members must share one target lifecycle and
one physical scanout owner. This future capability does not enable clone groups
in the current migration.

## 2. Ownership and invariants

Display owns:
- physical monitor evidence and logical `DisplayOutputId` allocation;
- connector/CRTC/mode route validation;
- issuance and membership mapping of `KmsPresentationTargetId`;
- target-generation activation and retirement through the device generation
  authority;
- concrete framebuffer guards and their destruction.

KMS owns:
- one presentation state per active `KmsPresentationTargetId`;
- current and pending framebuffer IDs for that target;
- submission-token reservation and exact event correlation;
- per-target frame sequence and page-flip lifecycle;
- confirmation that KMS no longer references a framebuffer before returning
  its ID to Display for guard retirement.

The generation authority validates both the originating Display output
incarnation and the presentation target incarnation. Both must be active and
must resolve to the same active CRTC for a submission. A stale output or target
generation must not mutate a token table, frame lifecycle, or framebuffer
ownership.

A target is retired only after all member outputs have been detached, KMS has
confirmed scanout disable, pending submissions have been resolved or the old
event stream has been permanently torn down, and Display has retired the
concrete framebuffer guards. Device close remains blocked while any output,
target, submission, event source, or framebuffer resource is still owned.

## 3. Intended module boundaries

The presentation domain must remain a small set of focused modules with one
manager/facade. Do not move every responsibility into the manager.

```text
aurea-kms/src/
  manager/
    kms.rs                         # public service facade; orchestration only
  presentation/
    mod.rs                         # narrow exports
    coordinator.rs                 # owner-thread orchestration only
    target.rs                      # opaque target ID (existing)
    targets/
      mod.rs                       # target registry exports
      registry.rs                  # target-to-state ownership and membership
      generation.rs                # target-generation validation adapter
      registration.rs              # validated target registration records
    lifecycle/
      mod.rs
      frame.rs                     # frame sequence and pending/current transition
      retirement.rs                # detach and framebuffer retirement decisions
    submission/
      mod.rs
      request.rs                   # validated scanout binding contract
      reservation.rs               # reserve/cancel/accept transition
    routing/
      mod.rs
      single.rs                    # exact-token single-target completion
      multi_target.rs              # aggregate transaction completion
```

These directories are introduced only when their first real implementation
moves into them. Do not create empty placeholder modules or duplicate the
existing root `events/` router. The existing `events/` domain remains the
kernel event decoding and token-routing primitive; `presentation/routing/`
contains only coordinator-facing policies if a distinct policy is actually
needed.

The manager must not own a second copy of target state, token state, framebuffer
state, or generation authority. It forwards typed requests to the coordinator
and exposes typed outcomes to Display.

## 4. Coordinator migration sequence

1. Introduce a typed target registration record carrying
   `KmsPresentationTargetId`, target generation, CRTC, and the Display output
   provenance needed for diagnostics and generation validation.
2. Add target-generation validation to the generation authority and to the
   immutable pending-submission record. Validate before mutating any lifecycle
   or token router.
3. Replace the coordinator's output-keyed presentation map with target-keyed
   presentation state. Keep a separate membership/provenance mapping; never
   use connector identity as the presentation-state key.
4. Migrate single-frame submission, batch reservation, exact page-flip
   completion, rollback, and disconnect/retirement to target identity.
5. Update `KmsManager` as a thin facade and migrate Display's single and batch
   registration/retirement handoffs.
6. Remove obsolete output-keyed KMS registration APIs only after every caller
   has moved. Do not preserve parallel legacy and target paths indefinitely.
7. Update architecture documentation and source-level references to describe
   the final ownership model.

Each step must leave one authoritative owner for each state transition. All
fallible identity, generation, CRTC, plane, and request checks happen before
the first mutation. Rollback may undo only a reservation known not to have been
accepted by the kernel.

## 5. Future extension points (not enabled now)

The contracts should not prevent later implementation of:
- clone groups with one target shared by multiple logical Display outputs;
- multi-target atomic transactions with one aggregate token and independent
  per-target completion accounting;
- multiple planes and overlays per target, with explicit plane ownership;
- color pipeline state (gamma, degamma, CTM, HDR metadata) scoped to the
  correct device/CRTC/plane capability;
- variable refresh rate and presentation timing policy;
- direct scanout eligibility and explicit fallback to composition;
- damage tracking and partial updates;
- capture/recording consumers that hold independent framebuffer-use leases;
- hotplug, mode changes, suspend/resume, GPU reset, and device reactivation;
- diagnostic tracing and bounded presentation telemetry.

These features must be added as separate contracts and focused modules when
their owning domains are ready. They must not be smuggled into target identity
or the KMS manager, and they must not weaken exact generation/token validation.

## 6. Explicit non-goals for this migration

- Do not enable clone groups.
- Do not add a renderer, compositor scene, color-management, capture, or
  recording implementation as part of this identity migration.
- Do not reintroduce Smithay or a compositor framework dependency.
- Do not run test campaigns, builds, or hardware validation while this
  migration block is being structurally completed.
- Do not create monolithic files, speculative APIs, or empty future scaffolding.
