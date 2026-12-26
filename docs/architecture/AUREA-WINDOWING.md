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

## Focus generation implementation

WindowingService owns a monotonic u64 focus generation alongside the focused WindowId. focus_snapshot() returns both values atomically. All lifecycle and workspace operations that change focus route through one checked transition; no-op transitions do not advance the generation. Counter exhaustion returns FocusGenerationExhausted before the focus or associated lifecycle mutation is committed. This generation identifies Windowing focus epochs only; it is not itself a text-input authorization token.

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

## Current implementation boundary

The native service currently provides:

- stable window identity reservation and registration;
- map, unmap, minimize, restore, maximize and destruction transitions;
- focus and stacking state;
- workspace creation, removal, switching and membership changes;
- logical geometry, centering, snap placement and output-relocation planning;
- immutable snapshots for consumers.

These are service-level capabilities only. The compositor crate is currently
an empty reconstruction boundary, so no production Wayland adapter currently
connects protocol surface lifecycle, configure acknowledgements, output work
areas or input focus to this service. Do not describe the desktop windowing
path as integrated until that adapter exists and owns the protocol-resource
mapping.


## Focus authority and generation boundary

WindowingService is the sole authority for the protocol-independent focused WindowId. The Wayland adapter owns the mapping from that identity to a live surface resource and the seat protocol focus. It must not maintain an independent policy-level focused-window value.

A focus generation is required because a WindowId alone cannot distinguish two separate focus epochs on the same window. The generation belongs to the Windowing focus state and advances whenever the authoritative focused identity changes, including transitions to or from no focused window. It does not advance for a no-op focus request. The generation must never wrap or be silently reused; exhaustion must fail closed and be represented in the owning transition result before the counter is changed.

Every operation that can change the focused identity must participate in the same transition path:

- focus and clear_focus;
- map_window when it assigns focus because none exists;
- unmap_window, minimize_window and remove_window when they remove the focused window and select a replacement;
- restore_window when it assigns focus;
- switch_workspace, remove_workspace and move_to_workspace when they change the focused window;
- workspace restoration, which establishes an initial no-focus state before windows are registered.

The service should expose the focused identity and its generation together as one immutable snapshot. Consumers must not read them in separate calls and risk observing values from different transitions. Generation advancement must be centralized so no lifecycle method can update focused without updating the generation.

The Windowing generation is not a text-input authorization token. aurea-wayland separately owns the active text-input-v3 resource identity and its generation. The compositor adapter combines the current Windowing focus generation with the current active text-input resource generation into TextTargetGeneration only when the user action is captured. At delivery it re-reads both authorities on the same compositor owner thread and compares the complete token before touching the target resource.

A surface may contain multiple editable fields. Therefore the active text-input resource generation must advance when the active text-input object changes, even when the focused WindowId and surface remain unchanged. Deactivation, resource destruction, client disconnect, seat focus loss and replacement must invalidate the active text-input target. Neither a cached Shell availability value nor a surface identity alone is sufficient authorization.

## Focus generation implementation

`WindowingService` now owns a monotonic `u64` focus generation alongside the focused `WindowId`. `focus_snapshot()` returns both values atomically. All lifecycle and workspace operations that change focus route through one checked transition; no-op transitions do not advance the generation. Counter exhaustion returns `FocusGenerationExhausted` before the focus or associated lifecycle mutation is committed. This generation identifies Windowing focus epochs only; it is not itself a text-input authorization token.

## Ownership rules

- Aurea Windowing is the sole owner of protocol-independent window identity,
  lifecycle, workspace membership, focus, stacking and logical geometry.
- Aurea Wayland owns Wayland display/client/surface resources and translates
  protocol events into Windowing operations. It must not duplicate window
  policy or retain a second authoritative window model.
- Aurea Input owns hardware-neutral input state. The compositor routes
  normalized input intent to the appropriate windowing and Wayland operations.
- Aurea KMS/Display owns output identity, modes and work-area facts. Windowing
  receives validated logical work areas; it does not own output handles.
- Aurea Shell requests window actions and consumes snapshots/events. It does
  not mutate Windowing's internal state.
- The compositor is a thin coordinator and protocol adapter, not another
  owner of window state.

## Change discipline

Keep each file limited to one domain responsibility. A manager coordinates
existing modules and owns shared state; it must not become a catch-all
implementation file. Add a child module when a responsibility has independent
inputs, outputs or lifecycle. Do not create wrapper layers that merely rename
or forward methods.

The service must remain platform-neutral and protocol-independent. Its
`Cargo.toml` currently declares no external dependencies. Do not add Wayland,
DRM, KMS, renderer or Linux input dependencies to this crate.

During architecture reconstruction, do not run builds, tests, CI, ISO creation
or hardware campaigns until the migration phase is declared ready for validation.
