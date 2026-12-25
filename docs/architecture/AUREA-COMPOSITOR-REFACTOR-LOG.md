# AureaOS compositor decomposition log

## 25 December 2026 — protocol handler boundary

The compositor's protocol trait implementations have been moved out of
`Aurea-Platform/aurea-compositor/src/compositor.rs` into
`Aurea-Platform/aurea-compositor/src/compositor/seat_handlers.rs`.

The new module is intentionally narrow: it contains only the transitional
legacy compositor backend implementations of `TabletSeatHandler`, `InputMethodHandler` and
`SeatHandler` for `AureaCompositor`. It does not become an input manager and
does not own keyboard, pointer, tablet, session or device policy.

This is a structural extraction, not legacy compositor backend removal. The trait adapters still
depend on legacy compositor backend and remain an explicit legacy boundary to be replaced after
the compositor's state and coordination responsibilities have been decomposed.

The next compositor refactoring unit remains the large state/constructor
boundary. Keep the root `compositor.rs` as a coordinator, split state by
cohesive ownership, and avoid moving unrelated input, DRM, rendering or
Wayland-server domains ahead of that work.

No tests, builds or CI were run as part of this change.


## 25 December 2026 — keyboard Settings operations

The Settings-facing keyboard operations have been extracted from the root
compositor implementation into `compositor/keyboard_settings.rs` (16 methods).
The module owns the compositor-side coordination for layout selection,
physical keyboard inventory and geometry preferences, and the guided
identification prompt. It does not own hardware event ingestion or key
translation; those remain in the AureaOS input domain.

The root `compositor.rs` now delegates this cohesive Settings boundary to the
child module. The extraction preserves the existing state fields and behavior;
it does not claim that keyboard state ownership has already been moved out of
the compositor. The next refactoring should continue decomposing the remaining
coordinator methods and state by actual ownership boundaries rather than
creating larger catch-all modules.

No tests, builds or CI were run.


## 25 December 2026 — construction boundary

The `AureaCompositor::new` constructor has been moved into
`compositor/construction.rs`. This file has one responsibility: assemble the
initial compositor state from the supplied display handle and
`CompositorSessionServices`. It does not discover devices, process events or
own platform lifecycle.

The constructor remains behaviorally unchanged and still performs the initial
tiling-settings synchronization after assembly. The root module no longer
contains the long field-by-field construction block. This is a separation of
construction from runtime coordination, not yet a decomposition of the
compositor's state ownership.

No tests, builds or CI were run.


## 25 December 2026 — remaining service boundaries

Three additional responsibilities have been moved out of the root coordinator:

- `compositor/session_services.rs` defines the construction capability bundle
  supplied by the session owner. The public crate-internal path remains
  `compositor::CompositorSessionServices` through a re-export.
- `compositor/clipboard_selection.rs` contains the synchronization of
  application-owned Clipboard offers with the transitional Wayland
  data-device selection adapter.
- `compositor/tablet_publication.rs` contains the three tablet pad/tool/client
  publication lifecycle operations, gated by the DRM feature.

These modules coordinate existing owners; they do not become replacement
clipboard, tablet-input or session services. The root compositor no longer
contains those method bodies or the session capability struct.

The remaining state declaration is still large and mixes Wayland protocol
resources with desktop, keyboard, pointer, output and interaction state. The
next structural phase must split that state by coherent ownership and update
construction at the same time; no further unrelated feature work should be
started before that boundary is addressed.

No tests, builds or CI were run.


## 25 December 2026 — runtime state ownership boundary

The `AureaCompositor` runtime state declaration has been moved into
`compositor/state.rs`. Its 108 fields are now visible only to the parent
compositor module and its focused child modules; the public type is re-exported
from `compositor`, preserving the existing external type path.

The root `compositor.rs` is now a 160-line module boundary and coordinator
declaration rather than a 900-line mixture of state, construction and service
operations. The state extraction is structural: it does not yet split the
108 fields into smaller domain-owned state aggregates. That is the next
necessary step, with construction updated alongside each aggregate so the
state does not simply become another monolithic file.

The extracted state still includes transitional legacy compositor backend protocol resources.
This refactor does not claim that legacy compositor backend has been removed.

No tests, builds or CI were run.

## 25 December 2026 — keyboard runtime state ownership

The keyboard runtime data has been separated from the compositor's flat
field list into `compositor/keyboard_runtime.rs`. The new
`KeyboardRuntimeState` owns only keyboard-domain runtime data:

- durable Num Lock preference;
- durable physical keyboard geometry preferences;
- privacy-preserving identities for connected keyboards;
- Emoji Picker's transient XKB Compose state;
- the pending standalone Super-key tap.

The compositor state now contains one `keyboard` aggregate for these values.
The constructor creates that aggregate in one place. Keyboard input,
physical-keyboard settings and Emoji Picker pointer handling now access the
aggregate explicitly through `self.keyboard` / `compositor.keyboard`.

This is a first bounded state-ownership extraction, not completion of keyboard
modularization: shortcut configuration/capture and keyboard layout/Settings
presentation still remain separate fields and are intentionally not folded
into this runtime aggregate until their ownership and call sites are migrated
as a coherent unit. Wayland seat/protocol resources remain outside this
keyboard runtime state.

No tests, builds or CI were run.

### Dependency boundary correction

The keyboard runtime aggregate is deliberately backend/protocol-neutral.
Its pending Super-key identity is stored as an opaque string token; conversion
from the current adapter's key identity happens at the adapter edge. The
runtime state module does not import legacy compositor backend or any legacy compositor backend type. New state
aggregates must follow this rule: depend on AureaOS service contracts and
neutral data types only. Existing legacy compositor backend protocol adapters are transitional
and must not leak into newly extracted domain modules.


## 25 December 2026 — AureaOS keyboard shortcut state

Global shortcut configuration, its render revision and the active shortcut
capture are now grouped in `compositor/keyboard_shortcut_state.rs`.
The aggregate depends only on the AureaOS desktop API's shortcut controller
and identifier types. It contains no Wayland protocol resource, backend type,
legacy compositor backend import or wrapper around a legacy object.

The compositor constructor assembles this domain state from the
session-provided shortcut controller. Keyboard event handling, shortcut
resolution, Settings pointer interaction and render invalidation now access
the same aggregate. This is ownership organization for an AureaOS service
contract; it is not an abstraction of the previous compositor backend.

No tests, builds or CI were run.


## 25 December 2026 — keyboard Settings state ownership

The Keyboard section's user-facing state has been moved out of the flat
`AureaCompositor` field list into
`compositor/keyboard_settings_state.rs`. The aggregate owns the active
Keyboard Settings subpage, the authoritative layout/physical-keyboard
snapshot, the shared AureaOS layout-manager capability, and the guided
identification presentation.

The constructor initializes this state as one domain unit. Keyboard Settings
operations, keyboard event handling, pointer interaction, text-field editing
and render-scene preparation now access the same aggregate. The separate
pointing-device Settings tab remains outside it because it belongs to the
pointing domain.

The new state module uses AureaOS API types and contains no legacy compositor backend or
Wayland-server resources. This completes this bounded keyboard Settings
state migration only; the compositor still has other mixed ownership domains
and legacy compositor backend protocol resources in its transitional state.

No tests, builds or CI were run.


## 25 December 2026 — native display runtime ownership

The compositor's AureaOS-owned output registry and frame scheduler now live
together in `compositor/display_runtime_state.rs`. The aggregate contains
only the native `OutputManager` and `FrameScheduler`; it deliberately does
not absorb legacy compositor backend `Output` resources, Wayland globals, surface membership,
or protocol callbacks.

Construction initializes the display runtime as one domain unit. Output
publication/configuration/reconciliation, frame scheduling, pointer placement,
tablet mapping, touchscreen mapping, workspace and window interactions,
Dock visibility, notification placement, and Settings hit testing now access
the output registry through this aggregate. Frame scheduling accesses its
scheduler through the same owner.

The output state remains transitional: the Wayland output map and surface
tracking still sit separately in the compositor because they contain protocol
resources. This extraction establishes a native display-policy boundary; it
does not claim the whole display pipeline or compositor is complete.

No tests, builds or CI were run.


## 25 December 2026 — windowing and workspace policy ownership

The compositor's native window/workspace policy state has been grouped in
`compositor/windowing_runtime_state.rs`. The aggregate now owns the
AureaOS `WindowManager`, per-workspace tiling configuration, the shared
tiling-settings controller and its revision bookkeeping, durable window
management preferences, drag/Snap preview state, and workspace identity,
desktop-item, selection, OSD and transition state.

The compositor constructor initializes this domain state as a unit.
Window lifecycle, workspace transitions, tiling/Snap interactions, desktop
selection/services, pointer placement and gesture paths, Dock visibility,
render-scene preparation, and the Shell presentation path now access these
values through the same windowing owner.

The aggregate deliberately contains no legacy compositor backend or Wayland-server resource.
Protocol surfaces and XDG resources remain outside it; this is native policy
ownership, not an attempt to wrap protocol objects. Application-menu state
and generic desktop interaction controllers also remain separate because
they have distinct service ownership.

This completes the bounded migration of the listed window/workspace policy
fields, not the compositor decomposition as a whole. Pointer interaction,
surface lifecycle, Wayland protocol resources and the remaining coordinator
responsibilities still require their own ownership boundaries.

No tests, builds or CI were run.


## 25 December 2026 — native pointing and interaction policy ownership

Created `compositor/pointing_runtime_state.rs` as the owner of native
pointing policy and physical-interaction state: pointer settings and logical
position, touch-contact qualification, interaction ownership/co-ordination,
interaction gesture state, consumed desktop-panel buttons, touchpad speed
drag, pointer-shake detection, cursor-location animation and trail state,
cursor warmup/recenter flags, and pointing Settings page selection.

The compositor constructor now initializes this domain through its
`Default` implementation. The corresponding pointer, cursor, touchscreen,
input-coordination, rendering, Shell-presentation and pointer-button paths
were updated to access the new owner.

The aggregate intentionally excludes legacy compositor backend seat/pointer handles, cursor
protocol resources, Wayland surfaces and tablet protocol publication. It is
an AureaOS policy-state boundary, not a wrapper around protocol objects.
Tablet calibration/device maps and touchscreen output assignments remain
separate because they are hardware mapping services rather than pointer
interaction state.

This is another bounded state-ownership migration; it does not complete the
compositor decomposition or remove legacy compositor backend from the repository. No tests,
builds or CI were run.


## 25 December 2026 — native windowing service foundation and legacy coupling correction

A repository inspection found that the compositor's
`WindowingRuntimeState` was not fully protocol-independent: its
`crate::window_manager::WindowManager` field transitively stores legacy compositor backend
`ToplevelSurface`, `WlSurface`, and legacy compositor backend geometry. The absence of a
direct `legacy compositor backend::` import in the aggregate did not make that dependency go
away. The aggregate's module documentation now identifies this field as
transitional legacy state; it must not be described as a completed native
windowing service.

Added the new workspace crate `Aurea-Platform/aurea-windowing`. Its initial
protocol-independent service model is split into focused files:
`geometry.rs` owns logical geometry, `workspace.rs` owns stable workspace
identity and ordering, `model.rs` owns opaque window identity and snapshots,
and `manager.rs` owns registration, mapping, focus, geometry, state and
workspace-membership policy. The public surface is exposed by `lib.rs`.
The crate manifest has no Wayland, legacy compositor backend, renderer or Linux backend
dependencies and is registered in the root Cargo workspace.

This is a new native service foundation, not a completed migration. The old
compositor `WindowManager` still owns protocol surfaces and remains in the
runtime path. The next step is to move policy and state transitions into
`aurea-windowing`, while a narrow Wayland protocol boundary maps opaque
`WindowId` values to live protocol resources. Do not copy the old
legacy compositor backend-dependent model into the new crate.

No tests, builds or CI were run.


## 25 December 2026 — native windowing service wired into compositor ownership

Extended `aurea-windowing` with workspace create/switch/remove operations,
window lookup, focused-window projection and floating-state control. Removing
a workspace migrates its windows to the replacement stable workspace identity
without changing window IDs or stacking order.

Added `aurea-windowing` as a direct compositor dependency and initialized
`WindowingService` in `WindowingRuntimeState.native`. The legacy
`window_manager` remains a separate field and is explicitly documented as
protocol-bound transitional state. This makes the new service part of the
actual compositor runtime composition, but does not yet route client surface
lifecycle events into it. That adapter and identity mapping are the next
required cutover; do not claim the old manager has been removed.

No tests, builds or CI were run.


## 25 December 2026 — first XDG window identity handoff

Added `compositor/window_protocol_registry.rs`, a focused protocol adapter
that maps native `aurea_windowing::WindowId` identities to direct
`wayland_server` `WlSurface` resources. The registry is held separately
from `WindowingRuntimeState`, so Wayland resources do not leak into the
policy service. The XDG `new_toplevel` boundary now reserves an AureaOS
identity and binds the surface before handing the toplevel to the still-live
legacy manager.

This is not yet a full lifecycle migration: the new identity is reserved but
the native service does not yet receive committed geometry or mapped/focus
transitions. The legacy manager still owns configure, mapping, geometry,
focus and destruction. The next cutover must move those policy transitions
to the native service and keep only resource translation in the Wayland
adapter. No tests, builds or CI were run.


## 25 December 2026 — native window lifecycle module split

Moved mapping, unmapping, focus and window destruction operations out of the
windowing service coordinator into the focused `aurea-windowing::lifecycle`
module. The manager now delegates lifecycle behavior to that module rather
than implementing those transitions inline.

Added explicit reservation tracking to the native service. A Wayland adapter
can reserve a stable `WindowId` before the first committed geometry, register
that exact reservation once, or cancel it if protocol-resource binding is
abandoned. Unknown or already-consumed reservations are rejected.

This is a native-service foundation only. The compositor's `client::commit`
path and XDG destruction path still need to route their transitions through
the protocol registry and `aurea-windowing`; the legacy window manager remains
active and legacy compositor backend has not been removed. No tests, builds or CI were run.


## 25 December 2026 — native window identity module split

Moved stable identity reservation, cancellation and initial registration into
`aurea-windowing::identity`. The coordinator no longer implements identity
allocation inline. Reservation IDs are tracked separately from registered
window records, and a reservation must be consumed exactly once by the
registration operation or explicitly cancelled by its protocol adapter.

The next integration step remains the XDG/Wayland adapter cutover: register
the first committed geometry in the native service, then route map, unmap,
focus and destruction events through `WindowProtocolRegistry` and the native
lifecycle service. The legacy manager and legacy compositor backend dependencies remain present.
No tests, builds or CI were run.


## 25 December 2026 — native XDG window lifecycle event bridge

The first committed XDG window buffer now crosses the protocol adapter boundary
as plain AureaOS data. The transitional compositor adapter projects logical
geometry into `aurea_windowing::WindowGeometry`; the native service registers
the previously reserved identity and receives subsequent committed geometry
changes without retaining a legacy compositor backend or Wayland object.

Buffer attach/removal transitions are forwarded to the native lifecycle
service as map/unmap operations. Mapping a window on the active workspace
updates native focus and stacking; mapping on an inactive workspace does not
steal focus. Geometry validation accepts positive client dimensions and leaves
interactive resize minimums to placement policy.

Destroyed toplevel roles are now reconciled after every Wayland dispatch cycle.
The compositor releases the protocol-resource mapping and removes the native
window record, or cancels an unconsumed reservation, before the transitional
window manager prunes its dead toplevel handle.

This is a real dual-write migration stage, not completion of the cutover.
The legacy manager still owns XDG configure policy, workspace/tiling placement,
interactive focus changes, maximize/minimize state, tab/Snap behavior and
render-facing toplevel handles. legacy compositor backend remains in the compositor and must
still be removed through native Wayland protocol services and rendering/input
ownership work. No tests, builds or CI were run.


## 25 December 2026 — native window focus synchronization

The compositor's single seat-focus entry point now mirrors toplevel focus into
`aurea-windowing` by resolving the focused Wayland surface through the
protocol identity registry. Native focus and stacking therefore follow the
same focus decisions used by pointer selection, keyboard navigation and
workspace transitions. Clearing seat focus clears native focus; moving focus
to a popup or another non-toplevel protocol surface preserves the parent
toplevel's native focus instead of incorrectly clearing it.

Native map/unmap transitions are idempotent. Replacing a buffer on an already
mapped window no longer raises it or steals focus; only the actual transition
from unmapped to mapped can establish initial focus.

This synchronizes native identity, geometry, map/unmap, destruction and
toplevel focus with the existing protocol adapter. The old manager still owns
configure negotiation, maximize/minimize state, tab/Snap behavior, workspace
placement and several rendering/input-facing queries. legacy compositor backend is still a
live compositor dependency. No tests, builds or CI were run.


A follow-up focus-policy correction keeps mapping and focus as distinct events:
mapping a newly visible window establishes native focus only when no window
currently owns it. If an application is already active, a newly mapped window
does not steal focus. The compositor seat-focus adapter remains authoritative
for explicit focus changes.


## 25 December 2026 — native snapshots enter the output render path

The actual output render-scene builder now receives the ordered snapshots from
`aurea-windowing`. For windows selected by the transitional workspace/tab
visibility policy, the native service supplies stacking order and committed
logical geometry. The Wayland boundary resolves each native identity to its
live toplevel resource only after the native snapshot has been produced.
Window chrome bounds are built from the same native geometry, so drawing and
hit-area presentation no longer take their position or size from the legacy
manager.

The legacy manager still selects workspace/tab visibility, supplies
transition-animation and tab-strip metadata, and retains the old Dock
presentation identity. This is intentionally a bounded migration stage:
workspace membership, minimize/maximize policy, hit testing, popup placement,
and several interaction paths still require native cutover. The older
`RenderScene::from_window_manager` path remains for transitional hit testing
and surface snapshots; only the real output rendering path now consumes the
native snapshot projection. No tests, builds or CI were run.


## 25 December 2026 — native snapshots enter the output render path

The actual output render-scene builder now receives the ordered snapshots from
`aurea-windowing`. For windows selected by the transitional workspace/tab
visibility policy, the native service supplies stacking order and committed
logical geometry. The Wayland boundary resolves each native identity to its
live toplevel resource only after the native snapshot has been produced.
Window chrome bounds are built from the same native geometry, so drawing and
caption hit-area presentation no longer take their position or size from the
legacy manager.

The legacy manager still selects workspace/tab visibility, supplies
transition-animation and tab-strip metadata, and retains the old Dock
presentation identity. This is intentionally a bounded migration stage:
workspace membership, minimize/maximize policy, hit testing, popup placement,
and several interaction paths still require native cutover. The older
`RenderScene::from_window_manager` path remains for transitional hit testing
and surface snapshots; only the real output rendering path now consumes the
native snapshot projection. No tests, builds or CI were run.


## 25 December 2026 — native workspace registry and transitions

The native `aurea-windowing` service now restores the persisted ordered
workspace identities, active workspace and next identity before client windows
are admitted. Its registry validates the same invariants as the transitional
compositor registry: non-zero unique IDs, a known active ID, bounded workspace
count and a next ID beyond every persisted identity.

Workspace switching now updates the native service by stable `WorkspaceId`,
and the compositor uses that native active-workspace state for the native
window snapshot path. Workspace creation and removal are mirrored into the
native registry, with explicit identity/replacement checks against the
transitional manager. Moving a toplevel between workspaces is also forwarded
through the protocol identity registry to the native service; the native
service receives only `WindowId` and `WorkspaceId`, never a Wayland resource.

The legacy manager still coordinates transitional tab/Snap/tiling placement,
protocol configure behavior and presentation metadata. This change moves
workspace identity, active-workspace selection and native window membership
into the AureaOS service, but does not yet remove the legacy manager or
complete minimize/maximize migration. legacy compositor backend remains present. No tests,
builds or CI were run.


## 25 December 2026 — native window state transitions

The native `aurea-windowing` service now owns a restore-geometry ledger keyed
by `WindowId`. Its lifecycle API can minimize a mapped window without
destroying its identity, restore it while preserving a pre-existing maximize
state, maximize into a work area supplied by display policy, and restore the
exact pre-maximize geometry. Removing a window also clears its retained
restore geometry.

The compositor adapter forwards minimize, Dock restore, maximize and explicit
maximize-restore transitions through `window_protocols` when a native window
record exists. This is intentionally guarded: protocol identity reservation
and binding are present, but native committed-geometry registration and mapped
state handoff are not yet complete for every toplevel. Until a native record
exists, the established legacy path remains responsible for that window; a
missing native record must not cause a user action to fail.

The Win+Down maximize-restore path now uses the same adapter as the window
caption's maximize/restore action. The service stores restore geometry
separately from visibility, so minimizing a maximized window does not erase
that geometry.

This is a partial state-transition handoff, not a completed WindowManager
replacement. Vertical maximize, output migration, tiling/snap geometry,
committed client geometry, configure acknowledgement and authoritative map/
unmap ownership remain transitional. legacy compositor backend is still present. No tests,
builds or CI were run.

## 25 December 2026 — Native geometry synchronization at compositor entry points

Added a narrow compositor lifecycle adapter that resolves a protocol surface to its reserved AureaOS WindowId, reads the transitional configure adapter's plain logical geometry, and updates the native window record. The adapter does not pass Wayland or legacy compositor backend objects into aurea-windowing.

The compositor-level move entry point now synchronizes successful location changes into the native record, and the automatic tiling application path does the same after a successful configure request. Rendering already consumes native snapshots, so these transitions no longer leave the rendered native geometry stale while waiting for a later client buffer commit.

This is an incremental synchronization step, not a completed ownership transfer: the legacy WindowManager still computes/holds configure geometry and several Snap, resize, maximize, and drag paths still call it directly. Those call sites must be migrated to a native-first geometry command before the legacy geometry model can be retired. No tests, builds, CI, or ISO builds were run during this architectural migration.

## 25 December 2026 — Snap, resize and drag geometry handoff

Extended the native geometry synchronization adapter to the compositor entry points used by side snapping, vertical maximize/restore, interactive resize, Snap Assist, pointer Snap Layouts, keyboard Snap Layouts, drag-to-snap, split placement, and live move updates. Each path updates the native AureaOS window record after its transitional protocol configure succeeds. The native window service remains free of Wayland and legacy compositor backend types.

This does not yet make geometry native-first: the legacy WindowManager still calculates requested placement and sends XDG configure events. Some specialized paths, including every group-level arrangement and any remaining direct geometry mutation, still need auditing and migration. The next architectural step is to move placement/restore geometry decisions into a protocol-independent AureaOS policy API and leave only configure translation at the Wayland boundary. No tests, builds, CI, or ISO builds were run.


## 25 December 2026 — native snap policy ownership

`aurea-windowing` now exposes `SnapEdge` and computes the logical half-area geometry through `WindowGeometry::snap_region`. Its `snap_window` operation validates the supplied work area and mapped window, updates native geometry, clears a stale maximize restore record, and marks the window floating.

The compositor's horizontal and vertical half-snap entry points now ask the native service for the target geometry when a native window identity is registered. The existing WindowManager remains a transitional XDG configure adapter; it receives the geometry returned by the native service. A fallback remains for protocol surfaces that have not completed native registration. This is a scoped ownership transfer, not completion of WindowManager removal.

No build, tests, CI, ISO or hardware diagnostics were run during this migration.


## 25 December 2026 — native initial window placement

`aurea-windowing` now owns the initial centering decision through
`center_window_in_work_area`. It uses the registered native window size and
the logical work-area origin/extent, validates the geometry and stores the
result in the native window record. Oversized windows are anchored to the
work-area origin on the axis where they do not fit.

The compositor no longer derives the initial center position from buffer
dimensions or performs a separate floating-point placement calculation. It
resolves the protocol surface to `WindowId`, asks the native service for
the resulting geometry, and passes only the selected origin to the
transitional WindowManager for XDG configure translation.

This advances initial placement policy ownership, but the transitional manager
still handles protocol configure and remains in other placement, tiling,
visibility and tab paths. legacy compositor backend removal is not complete. No build, tests,
CI, ISO or hardware diagnostics were run.


## 25 December 2026 — native-first maximize and restore

The compositor now asks aurea-windowing to commit maximize state and its restore-geometry record before the transitional WindowManager receives the corresponding XDG configure request. A native rejection prevents the protocol-side transition from proceeding. On restore, the native service restores its saved geometry first; the legacy manager then translates the transition into the client configure protocol. The synchronization adapter reconciles the native record after the configure adapter accepts the change.

If the transitional adapter rejects a maximize after the native service has accepted it, the compositor rolls back the native maximize record rather than leaving the two state stores knowingly divergent. Surfaces without a native window record continue through the transitional path while native registration is incomplete.

This makes the maximize/restore decision native-first for registered windows, but the legacy manager still retains its own compatibility state and performs XDG configure translation. Vertical maximize/restore and multi-output geometry migration remain separate work. legacy compositor backend is still present. No build, tests, CI, ISO or hardware diagnostics were run.


## 25 December 2026 — native-first vertical maximize and restore

The native windowing lifecycle now exposes maximize-to-explicit-geometry, retaining the exact pre-transition geometry in its existing restore ledger. Full-area maximize delegates to the same operation, so full and partial-axis maximize share one native state transition.

The compositor's vertical maximize path now submits its output-bounded target geometry to aurea-windowing before asking the transitional manager to emit the XDG configure. If the protocol adapter rejects the change, the native restore record is rolled back. Vertical restore similarly restores native geometry first, then asks the protocol adapter to configure the client; if that adapter rejects the restore, the native maximize state is reinstated using the previous target geometry.

The legacy manager still retains compatibility state and performs configure translation. Output selection and the vertical target's horizontal placement are still calculated at the compositor/display boundary; only the window state and restore geometry are now native-first. legacy compositor backend remains present. No build, tests, CI, ISO or hardware diagnostics were run.


## 25 December 2026 — native window relocation across outputs

The native windowing service now owns the geometry mapping used when a window moves between logical output work areas. Its relocation policy preserves the window center's relative position, scales that position to the destination work area, constrains the window size to the destination, and clamps the result so the window remains inside the destination bounds. For maximized windows it relocates the saved restore geometry while keeping the native maximized geometry equal to the destination work area.

The compositor still discovers enabled outputs and chooses the adjacent destination from display topology. It now passes source and destination work areas to aurea-windowing and uses the returned native geometry for the XDG configure adapter. Maximized windows retain their maximized state on the destination, with their restore geometry relocated by the native service.

The legacy WindowManager still performs protocol configure translation and retains compatibility state; output selection remains display/compositor policy. This is not yet a complete output-management ownership transfer. legacy compositor backend remains present. No build, tests, CI, ISO or hardware diagnostics were run.


## 25 December 2026 — aurea-windowing manager decomposition

The windowing service coordinator has been reduced to shared service state,
construction, and module coordination. Its operational policies are now kept
in focused child modules under `aurea-windowing/src/manager/`:

- `geometry.rs`: restore geometry lookup, validated geometry updates,
  initial centering, output relocation, and Snap placement.
- `workspaces.rs`: persisted workspace restoration, creation, switching,
  removal, and window membership changes.
- `state.rs`: window queries, focus projection, floating/state updates,
  snapshots, and topmost-window selection.

The parent `manager.rs` declares these modules and owns the shared registries
and counters used by the service. Existing identity and lifecycle operations
remain in their dedicated crate-level modules; protocol-resource translation
remains outside `aurea-windowing`.

The coordinator is now approximately 60 lines rather than containing the
geometry, workspace, and snapshot implementations. The module imports and
visibility required by the existing lifecycle implementation were adjusted
for the split. This is a source-level structural change only: no build, test,
CI, or hardware validation was run, as required during this migration phase.


## 25 December 2026 — window geometry policy decomposition

The geometry operation module has been reduced to a small module coordinator.
Its independent policies now live in `manager/geometry/`:

- `placement.rs` owns validated geometry updates, restore-geometry lookup
  and initial centering.
- `relocation.rs` owns mapping a window's geometry between logical output
  work areas, including the saved restore geometry of maximized windows.
- `snap.rs` owns the native half-area snap transition.

The parent `manager/geometry.rs` only declares these focused modules. This
keeps the windowing service's geometry operations out of the central manager
and separates placement, output relocation and snapping without introducing
protocol or platform dependencies. The architecture boundary and source map
are documented in `docs/architecture/AUREA-WINDOWING.md`.

No build, tests, CI or hardware validation were run during this migration.


## 25 December 2026 — transactional native output relocation

Split native output relocation into a side-effect-free planning operation and
a guarded commit. The plan carries the expected current geometry and optional
maximize restore geometry, plus the computed destination values. Commit checks
that the window is still mapped, not minimized, and still matches the source
state before changing either the current geometry or restore ledger.

The compositor now obtains the native plan before changing the transitional
window state, uses its target geometry for XDG configure translation, and
commits the native plan only after the legacy adapter has accepted the
relocation. The old immediate service method remains as a plan-and-commit
compatibility wrapper.

This prevents a failed configure request from leaving native output geometry
relocated in advance. It does not make the legacy adapter transactional:
partial mutations inside a failed legacy operation remain a separate
compatibility-layer concern. No build, tests, CI, ISO or hardware validation
were run, in accordance with the migration constraint.


## 25 December 2026 — native-first minimize and restore

Minimize and Dock restore now transition registered windows through
aurea-windowing first. The compositor applies the matching transitional
WindowManager operation only after native acceptance. If the transitional
adapter rejects the operation, the native state is rolled back. Native
rejection is now propagated to the caller rather than being logged while
returning success.

The native restore ledger remains intact across minimize/restore, including
for maximized windows. Workspace selection and XDG configure translation
remain at the compositor boundary. No build, tests, CI, ISO or hardware
validation were run.
