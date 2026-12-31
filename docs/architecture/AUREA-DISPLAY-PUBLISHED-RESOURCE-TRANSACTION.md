<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Display published-resource transaction

**Status:** route-centric and group-aware runtime ownership transactions are implemented; Desktop caller migration and later hardware lifecycle/retirement integration remain separate work.

## 1. Purpose

A published device transition can replace resources in two different shapes:

- **Route-centric:** one framebuffer guard and one mode blob per route. This remains valid only when each prepared route owns a distinct physical CRTC.
- **Group-aware:** one physical framebuffer guard and one mode blob per CRTC, shared by every logical output in that scanout group.

The two shapes must not be mixed. A group-prepared transition cannot enter the route-centric transaction. The route-centric path rejects it explicitly and the group-aware path consumes only the group-owned prepared bundle.

The transaction coordinates ownership after the existing Published boundary. It does not submit an atomic modeset, confirm kernel state, publish output topology, or retire superseded framebuffers. Those remain separate lifecycle boundaries.

## 2. Shared invariants

1. One immutable `DisplayTransitionIdentity` governs the complete operation.
2. Every resource and membership belongs to the exact DRM device identity and generation.
3. No active owner is mutated until the complete batch has passed semantic validation and all destination capacity has been reserved.
4. Framebuffer IDs are unique in the incoming physical batch and absent from the active framebuffer registry.
5. Mode blobs match the transition's DRM identity and device generation.
6. Superseded active mode blobs move into the retirement queue; publication never destroys them.
7. A framebuffer lifecycle lease is acquired once per concrete framebuffer guard, not once per logical output.
8. The transition cannot advance to `ResourcesCommitted` until the corresponding ownership transaction has completed.
9. A rejected commit retains all staged guards and any lease debt for explicit recovery.
10. A staging validation failure occurs before extraction and leaves the prepared bundle intact.

## 3. Route-centric transaction

The route-centric handoff has the following phases:

`Published -> Preflighted -> Staged -> Committed`

- `preflight.rs` validates the exact route/output/generation set, prepared-resource identity, output registry, framebuffer keys and mode-blob descriptors.
- `staging.rs` extracts both guards for every prepared route under one non-clonable owner. A partial extraction restores prior resources to their exact route; failed restoration remains explicitly owned by the error.
- `commit.rs` reserves framebuffer and active-mode capacity, admits one framebuffer lease per route, then performs non-fallible ownership insertion.
- `recovery.rs` retains staged route guards and any unreconciled lease debt after a failed commit.

The route-centric commit rejects duplicate physical CRTCs. It must not be used to represent clone groups.

## 4. Group-aware transaction

The group-aware path has its own staging and commit boundary:

`Published -> GroupValidated -> GroupStaged -> GroupCommitted`

### Group validation and staging

`group_staging.rs` validates the complete membership replacement set, including retained and membership-only groups that do not allocate new physical resources. For every logical member it checks:

- output identity, connector, CRTC and generation;
- consistency of cached route mode/clone metadata when present;
- one shared `KmsPresentationTargetId` and target generation for all members of a physical group;
- unique physical presentation targets across the complete membership set;
- unique primary-plane assignments across newly prepared physical groups.

For each newly allocated physical group (addition or reconfiguration), it also checks the framebuffer key and mode-blob device incarnation. Only after all validation and capacity reservation succeeds does it extract the framebuffer and validated mode-blob group.

A staged physical group keeps the full logical membership snapshot but records one allocation-output provenance. That representative output is not treated as the owner of all logical submissions; the complete membership remains authoritative in `DisplayScanoutGroupRegistry`.

Retained and membership-only groups have no newly staged framebuffer or mode blob. Their existing physical resources remain in their current owners.

### Group commit

`group_commit.rs` validates the staged physical resources and prepares the complete membership batch. It reserves:

- framebuffer registry capacity for one record per newly prepared physical group;
- active-mode and retirement capacity for one mode blob per physical CRTC;
- all temporary transfer buffers;
- one lifecycle framebuffer lease per newly prepared physical group.

Only then does it insert the physical framebuffer guards, replace the active CRTC mode blobs and commit the membership replacement batch. The commit phase has no recoverable partial-mutation branch.

A mode replacement moves the previous CRTC blob to the existing retirement queue. A previous framebuffer remains in the framebuffer registry until the appropriate KMS presentation-completion or confirmed-detach path proves that its scanout reference has ended.

### Group recovery

`group_recovery.rs` retains exactly one framebuffer guard and one mode blob per staged CRTC. It retries destruction without dropping failed guards and releases lease debt only after all corresponding framebuffer guards have been destroyed.

The runtime-facing entry point is `DisplayDeviceRuntime::commit_published_scanout_groups`. It revalidates every logical output and physical presentation-target generation against the active KMS generation authority, reserves recovery capacity before extraction, and moves failed commit resources into runtime-owned group recovery.

## 5. Transition lifecycle gate

The `Published` state records that the output snapshot is visible; it does not prove that resource ownership has been accounted for. The explicit `ResourcesCommitted` state is the accounting boundary between publication and retirement.

The route-centric runtime entry point is `DisplayDeviceRuntime::commit_published_resources`. The group-aware entry point is `DisplayDeviceRuntime::commit_published_scanout_groups`. Each accepts only its matching prepared-resource representation and advances the same transition slot to `ResourcesCommitted` only after the relevant owners accept the complete batch.

A preflight or group-staging rejection leaves the prepared bundle and `Published` state unchanged. A commit failure moves the transition to `Unresolved`; the runtime retains staged resources and lease debt in the matching recovery owner. Device close is blocked while either recovery queue remains non-empty.

## 6. Module boundaries

The implementation belongs under
`Aurea-Platform/aurea-display/src/published_resources/`:

- `preflight.rs`, `staging.rs`, `commit.rs`: route-centric validation and ownership transfer;
- `group_staging.rs`, `group_commit.rs`: group-aware validation and ownership transfer;
- `recovery.rs`, `group_recovery.rs`: explicit recovery owners for their respective resource shapes;
- `error.rs`, `transaction.rs`, `group_transaction.rs`: typed transaction failures;
- `mod.rs`: narrow coordinator and type exports.

The coordinator owns sequencing only. Framebuffer registry internals, active-mode retirement and membership authority remain with their existing owners.

## Physical preparation and logical membership boundary

`DisplayPreparedPhysicalScanoutGroup` now owns one physical CRTC's framebuffer and validated mode-blob group without embedding logical output IDs or output generations. Its immutable preparation evidence includes the device incarnation, CRTC identity, target mode, clone-group identity, exact connector set and native selections.

After output publication has assigned authoritative IDs and generations, `DisplayPhysicalScanoutGroupManager::bind_published_membership` validates the complete membership against that physical evidence and converts it into the existing `DisplayPreparedKmsScanoutGroup` ownership type. A failed binding returns the original physical owner with its resource guards intact. `bind_matching_published_membership` resolves exactly one replacement by physical group identity from the complete replacement slice, rejects missing or duplicate matches before consuming the replacement, and preserves the physical owner on every failure. This keeps CRTC-to-membership selection in the physical-group coordinator rather than duplicating matching logic in Desktop callers. `bind_published_membership_batch` applies that binding across all newly prepared physical owners, rejects transition mismatches and duplicate CRTCs before consuming any owner, and returns both already-bound groups and every still-unbound physical owner if a later group fails. The membership replacement slice remains borrowed throughout, so its complete recovery context is retained by the caller. `prepare_published_group_set` now composes that batch binding with `DisplayPreparedKmsScanoutGroupSet::new`, validating the complete membership replacement set (including Retained and MembershipUpdate groups) against the transition. If binding fails, it returns bound groups, unbound physical owners and all memberships; if set validation fails, it returns all bound groups and memberships. Desktop's `DisplayScanoutGroupCoordinator::prepare_published_resource_set` now delegates to this Display-domain operation, keeping Desktop's group-planning manager as the composition boundary without duplicating resource ownership validation. The worker still has no caller assembling physical owners and exact output bindings, so this is a coordinator API rather than a completed worker integration.

The per-device Desktop preparation method now consumes `DisplayTargetScanoutGroup` topology data and returns `DisplayPreparedPhysicalScanoutGroup`, so physical allocation no longer requires a published logical membership. The post-publication binding coordinator is available, but no worker caller currently assembles the complete physical set, publishes outputs, binds all memberships and commits the group transaction. No end-to-end clone activation is claimed.

## 7. Remaining integration work

- Migrate the Desktop topology/resource-preparation caller to assemble and install `DisplayPreparedKmsScanoutGroupSet` for physical groups, then call `commit_published_scanout_groups` after publication. The runtime entry point now exists, but the Desktop caller has not yet been switched.
- Keep the route-centric caller for non-clone route sets only; never use it for a group-prepared transition.
- Complete group-level presentation completion and confirmed-detach retirement so replaced or removed physical framebuffers and mode blobs are retired only after exact KMS evidence.
- Review the full transition teardown path with group-owned prepared bundles and unresolved recovery records before enabling hardware validation.

No build, test, CI, ISO or hardware validation is implied by this contract.
