# AureaOS Windowing Service

## Purpose

`aurea-windowing` owns protocol-independent window and workspace policy.
It stores stable identities, logical geometry, lifecycle state, workspace
membership, focus and stacking. It does not own Wayland resources, client
objects, output handles, rendering objects or input-device handles.

The compositor is an adapter: it translates protocol events and display
work-area information into AureaOS identifiers and plain logical values.
The service returns policy decisions and state snapshots; protocol configure
messages remain at the adapter boundary.

## Source layout

```text
src/
  lib.rs                 Public API and module exports
  model.rs               Window identity, record, state and snapshot
  geometry.rs            Logical geometry and snap-edge value types
  identity.rs            ID reservation and initial registration
  lifecycle.rs           Map, unmap, focus, minimize, maximize and removal
  workspace.rs           Stable workspace identity and ordering
  manager.rs             Shared state and service construction
  manager/
    state.rs             Read-only queries, snapshots and state projections
    layout.rs            Floating versus automatic-placement participation
    workspaces.rs        Workspace operations over window records
    geometry.rs          Geometry policy module coordinator
    geometry/
      placement.rs       Geometry updates and initial centering
      relocation.rs      Mapping geometry between output work areas
      snap.rs             Half-area snap transition
```

## Ownership boundaries

- `model.rs` contains data only; it has no protocol or platform dependencies.
- `geometry.rs` defines logical geometry values and deterministic snap regions.
- `identity.rs` allocates stable window identities and registers initial records.
- `lifecycle.rs` owns visibility, focus, minimize/maximize and destruction transitions.
- Public state changes must go through lifecycle operations; callers cannot assign `WindowState` directly. This preserves the relationship between mapped visibility, maximize restore geometry, minimize/restore and focus.
- `workspace.rs` owns workspace identity, ordering and validation.
- `manager.rs` owns shared registries and counters and declares focused operation modules.
- `manager/state.rs` is read-only; `manager/layout.rs`,
  `manager/workspaces.rs` and `manager/geometry/*` implement focused mutations.
- `commit_window_geometry` accepts geometry committed by the protocol adapter;
  it does not overwrite the saved pre-maximize restore geometry.
- The compositor's protocol identity registry is the only mapping between a
  native `WindowId` and a Wayland surface. Protocol resources never enter this crate.

## Current migration boundary

The native service has stable identity, registration, map/unmap, focus,
destruction, workspace membership, logical geometry, snap, maximize/restore,
and output relocation operations.

The compositor still has transitional configure and presentation paths that
must be migrated before the old window model can be retired. In particular,
tiling/tab visibility and some configure decisions still depend on that
adapter. This document does not claim that the compositor cutover is complete.

## Dependency policy

This crate must remain protocol-independent and platform-neutral. Its
`Cargo.toml` currently declares no external dependencies. New operations
must use AureaOS-owned value types and service contracts; do not add backend,
protocol-server, rendering or input dependencies here.

## Change discipline

Keep each file limited to one domain responsibility. A manager coordinates
existing modules and owns shared state; it must not become a catch-all
implementation file. Split a responsibility into a child module when its
policy has independent inputs, outputs or lifecycle. Do not create wrapper
layers that merely rename or forward methods.

During the architecture migration, do not run builds, tests or CI until the
migration phase is declared ready for validation.


## Transactional output relocation

Output relocation is split into a read-only planning phase and an explicit
commit. `plan_window_relocation` calculates the destination geometry and,
when maximized, the relocated restore geometry without mutating service state.
The plan records the source geometry and restore-ledger value so
`commit_window_relocation` can reject a stale plan if the window changed
between planning and commit.

The compositor now requests this plan, applies the corresponding transition
through the transitional XDG configure adapter, and commits the native plan
only after that adapter accepts the geometry. A rejected configure therefore
does not leave the native geometry or restore ledger prematurely relocated.
The existing immediate relocation method remains as a compatibility wrapper
for callers that intentionally want plan-and-commit in one operation.

This narrows one dual-write failure window; it does not remove the legacy
WindowManager or complete output-management ownership transfer. No build,
tests, CI, ISO or hardware validation were run.


## Native-first minimize and restore transitions

For registered windows, minimize and Dock restore now update the native
windowing service before asking the transitional WindowManager to translate
the operation into protocol-side state. If the transitional operation rejects
the request, the compositor rolls back the native state: restore after a
rejected minimize, or minimize after a rejected restore. A native rejection
now stops the operation instead of allowing the compositor to report success
with divergent state.

The native service continues to preserve maximize restore geometry while a
window is minimized. Workspace selection remains a compositor responsibility,
and unregistered protocol surfaces retain the transitional fallback path.
This is a bounded lifecycle ownership transfer, not removal of the legacy
WindowManager. No build, tests, CI, ISO or hardware validation were run.
