<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Display published-resource transaction

**Status:** runtime transaction integrated; hardware lifecycle and retirement wiring remain separate work.

## 1. Purpose

A published device transition owns two independent classes of replacement
resources for every prepared KMS route:

- the GBM/KMS framebuffer guard, which must move into
  `DisplayFramebufferRegistry`;
- the KMS mode blob, which must move into `DisplayActiveModeOwner`.

The existing batch operations are atomic only within their own owner. Calling
the framebuffer batch and mode batch sequentially is not an atomic handoff:
the first owner may accept its resources while the second rejects its batch.
A transition must not be considered fully accounted for in that condition.

This contract coordinates those two transfers. It does not submit an atomic
modeset, confirm kernel state, publish output topology, or retire superseded
resources. It begins only after the existing Published boundary.

## 2. Required invariants

1. One immutable `DisplayTransitionIdentity` governs the complete operation.
2. The supplied route/output/generation set is an exact permutation of the
   prepared resource routes. Equal lengths alone are insufficient.
3. Every route belongs to the runtime's exact DRM device identity.
4. Each route and output is unique; each physical CRTC is unique while clone
   presentation remains unsupported.
5. Every published output matches its route's device, connector, CRTC and
   output generation.
6. Every prepared framebuffer and mode blob is still present before staging.
7. Every mode blob matches both the transition's DRM identity and device
   generation.
8. Framebuffer IDs are unique in the batch and absent from the active
   framebuffer registry.
9. No active owner is mutated until the entire batch has passed preflight and
   both resource classes have been staged under one transaction owner.
10. A rejected preflight or staging operation returns every resource to its
    exact original prepared route. A failed restoration must return the
    un-restored guard to an explicit unresolved owner; it must never be
    discarded or hidden behind a generic error.
11. Once commit begins, both owner commits must be infallible by contract:
    all semantic validation and capacity reservation must already have
    succeeded. The commit phase must not contain a recoverable partial-failure
    branch.
12. The transition remains occupied and cannot be marked Completed while
    either resource class is pending or unresolved.

## 3. Transaction phases

The coordinated handoff has the following phases:

`Published -> Preflighted -> Staged -> Committed`

### Preflighted

A dedicated preflight value is built from read-only state. It contains the
validated route/output/generation bindings and the exact prepared-route
identity mapping. It verifies all framebuffer-registry keys and active-mode
owner constraints without mutating either owner.

The route collection is compared against every prepared entry by full
`DisplayTargetRoute` equality. The check rejects duplicates, omissions and
substitutions, even if the collection length matches.

### Staged

The coordinator takes both guards for every route from the prepared bundles
and holds them in one non-clonable staged transaction object. No active
registry or mode owner has accepted any part of the batch yet.

If extraction fails, already extracted resources are restored to their exact
route. Every failed restoration remains in the staged error value so the
caller can retain it under an explicit unresolved state.

### Committed

Before mutation, each destination owner validates and reserves the capacity
needed for its complete batch. The framebuffer registry and active-mode owner
then expose narrow prevalidated commit operations. Those operations perform
only ownership insertion/replacement and cannot return a validation error.

The active-mode owner moves superseded mode blobs to its retirement queue;
it does not destroy them. The framebuffer registry retains every new
framebuffer guard. The staged transaction is consumed only after both owner
commits have completed.

## 4. Module boundaries

The implementation belongs under
`Aurea-Platform/aurea-display/src/published_resources/`:

- `preflight.rs`: exact route-set, output-generation, descriptor and owner
  validation;
- `staging.rs`: extraction of both resource classes and exact restoration;
- `commit.rs`: capacity reservation and the non-fallible two-owner commit;
- `error.rs`: typed errors that retain all resources not restored;
- `transaction.rs`: typed runtime transaction errors that preserve ownership
  of unresolved guards;
- `mod.rs`: narrow coordinator and type exports.

The coordinator owns sequencing only. It must not duplicate framebuffer
registry internals, mode-blob retirement logic, or prepared-bundle storage
logic. Those remain with their existing owners.

## 5. Transition lifecycle gate

The current `Published` state records that the output snapshot is visible;
it does not prove that the two resource handoffs have completed. The
implementation must represent the intermediate resource-accounting phase
explicitly (initially named `PublishedResourcesPending`) or use an equivalent
typed pending record.

The runtime now exposes `DisplayDeviceRuntime::commit_published_resources`.
It performs the read-only preflight, stages both resource classes under one
owner, and commits the framebuffer registry and active-mode owner as one
serialized operation. Only after both owners accept the complete batch does
the transition slot advance from `Published` to `ResourcesCommitted`.

`begin_transition_retirement` now accepts only `ResourcesCommitted`; a direct
`Published -> Retiring` transition is rejected. Completion remains reachable
only through `Retiring`. A staging or commit failure moves the slot to
`Unresolved` and returns an error that retains all guards not restored to the
prepared bundle.
A failure that cannot restore all guards moves the transition to
`Unresolved`, retaining the exact outstanding resources.

`mark_transition_completed` must not bypass this gate. Completion must be
validated by the transition record's resource-accounting state, not merely by
the caller's requested enum transition.

## 6. Compatibility and scope

The existing single-route and independent batch APIs remain legacy primitives
until all call sites are migrated to the coordinated transaction. They must
not be used by the production multi-route publication path once the
coordinator is wired.

This work does not enable clone presentation, alter KMS submission semantics,
change physical scanout-disable behavior, or introduce tests/build/CI/ISO
activity during the current architecture phase.

## 7. Remaining integration work

- The production publication caller must now be switched to
  `commit_published_resources`; the legacy independent promotion methods must
  not be used for a multi-route publication path.
- Recovery orchestration must consume the retained staging/commit errors and
  keep their guards under an explicit unresolved owner until safe recovery or
  device teardown can account for them.
- The transition must remain unresolved if resource accounting succeeds but
  any later publication/retirement invariant cannot be proven.

No build, test, CI, ISO or hardware validation is implied by this contract.
