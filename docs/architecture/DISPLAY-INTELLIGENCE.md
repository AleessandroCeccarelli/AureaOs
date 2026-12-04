<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Display Intelligence

## Purpose

Aurea Display Intelligence is the planned AureaOS subsystem for discovering display capabilities and selecting appropriate display modes and refresh strategies.

Its goal is to make display configuration automatic by default while keeping clear, predictable manual controls available to the user.

The Aurea compositor already provides initial DRM device discovery, connector discovery, output lifecycle management, and Wayland output publication.

The technology-independent display API foundation exists in `components/aurea-desktop-api/src/display/`. It describes modes, verified capabilities, VRR ranges, logical placement, per-display scaling, automatic/manual policy, lifecycle events, and a transactional display-manager contract. The compositor now has an initial `CompositorDisplayManager` provider connected to its Calloop-owned KMS configuration queue. The service supports validated fixed-mode, scale, and position requests; enable/disable, verified VRR, adaptive refresh, and the user-facing Settings interface remain incomplete.

## Product Principles

- AureaOS, not the Fedora base distribution, owns display policy and user-facing decisions.
- Linux kernel drivers and DRM/KMS provide the hardware interfaces used to discover capabilities and apply supported configurations.
- Smithay GLES2 through EGL is the sole graphics backend. Vulkan, Pixman and every other software-renderer fallback are outside the AureaOS graphics path. Hardware without a working GLES2/EGL + DRM/KMS path is unsupported for Roma 1.0; report the missing capability rather than silently switching renderers.
- The monitor and graphics driver define the actual limits. AureaOS must never request unsupported resolutions, refresh rates, or VRR ranges.
- Automatic management is the default experience; manual configuration remains available.
- Each connected display is discovered and managed independently.
- Capability discovery and policy decisions are separate from the compositor's rendering and protocol responsibilities.
- Existing compositor responsibilities must not be duplicated by a separate display service.

## Subsystem Architecture

### Display Capability Service

Discovers and maintains a capability profile for each connected display, using information exposed by DRM/KMS, connector properties, EDID, and the active graphics driver.

The current compositor provides initial foundations for this work:

- DRM connector discovery.
- Supported display mode discovery.
- Stable output identity generation.
- Output registration and removal.
- Logical output configuration and layout.

These foundations do not yet constitute a complete display capability service.

The planned capability profile should include, when available:

- Stable display and connector identity.
- Supported resolutions and display modes.
- Available fixed refresh rates for each mode.
- Whether the connector and CRTC path supports variable refresh rate.
- The effective VRR range and relevant driver constraints, when they can be established reliably.
- Physical and logical display properties needed by the desktop.

EDID data is useful input, but it is not by itself a guarantee that a feature is usable. Driver-reported properties and the active display pipeline must also be checked.

Unknown or contradictory capabilities must be treated conservatively.

### Aurea VRR

Aurea VRR is the planned adaptive-refresh strategy for displays and display pipelines that support variable refresh rate.

It should coordinate presentation with the actual frame cadence and the effective VRR limits.

It may allow the display to follow low or high frame rates within the supported range, subject to driver behavior, synchronization, and panel limitations.

The service must not assume that every VRR display supports 1 Hz.

Minimum and maximum rates are hardware- and driver-dependent. Low Framerate Compensation (LFC), when available, may help handle frame rates below the native VRR minimum; it must not be assumed without capability evidence.

VRR support will depend on the complete graphics and presentation pipeline, not simply on detecting a compatible monitor.

### Aurea Fixed Refresh

Aurea Fixed Refresh is the planned fallback strategy for displays that do not support VRR, or for situations where VRR is unavailable or unsuitable.

It selects among the fixed modes exposed by the display and graphics driver.

Selection should consider:

- Active workload.
- Presentation cadence.
- User preferences.
- Power consumption.
- Stability and compatibility.

It must not claim to provide continuous variable refresh on fixed-refresh hardware.

### Display Policy Engine

The Display Policy Engine coordinates capability profiles, user preferences, desktop context, and system constraints to choose a display policy.

Context may include:

- Compositor presentation timing.
- Frame cadence.
- Fullscreen state.
- Known application presentation hints.
- Desktop animation activity.
- Power policy.

The initial design should use explicit system and compositor signals rather than inspecting application pixels or private content.

The policy engine should:

- Choose a valid resolution and refresh strategy for each display.
- Prefer VRR when supported and appropriate.
- Otherwise select a suitable fixed refresh mode.
- Avoid unnecessary mode changes and oscillation through hysteresis, minimum dwell times, and safe transitions.
- Respect manual user choices and explicit application or system constraints.
- Handle display hotplug, session changes, suspend/resume, and driver capability changes.
- Provide a safe fallback if capability discovery or mode application fails.

### DRM/KMS Backend

The DRM/KMS backend is the planned boundary for applying display configuration through the kernel DRM/KMS interfaces and active graphics driver.

It must report success, failure, and the effective state back to the subsystem.

The backend is an implementation boundary, not the policy owner.

AureaOS decides what it wants; DRM/KMS and the driver determine whether the requested configuration can be applied.

The compositor owns DRM devices, GBM/EGL/GLES resources, Smithay presenters, and the Calloop event loop. The display service submits requests through this existing ownership model and must never open a competing DRM device-management path.

### Compositor Integration

The Wayland compositor supplies trusted presentation and output lifecycle information and applies display state changes requested by the display subsystem.

The current compositor provides output lifecycle management, publishes registered outputs as Wayland output globals, and routes first post-modeset frames through Smithay presenters before committing the logical configuration.

The source contains the Smithay GLES2/EGL frame presenter and transactional physical mode-setting path. The display-manager bridge submits validated requests to this owner. Integrated Fedora builds, automated tests, and representative physical-display validation are required before this block can be called complete.

The compositor should not contain the entire adaptive policy engine.

The boundary between the display subsystem, compositor, and DRM/KMS backend must be explicit. The design must avoid competing owners of the same DRM device or display state.

## User Experience

The planned **Settings → Display & Video** interface should provide:

- **Automatic — AureaOS:** recommended default. AureaOS chooses a suitable resolution and refresh strategy using detected capabilities and current context.
- **Manual:** lets the user choose a supported resolution and fixed refresh rate where available.
- A clear indication of the active display, supported modes, VRR availability, and current management mode.
- A safe confirmation and revert flow when applying a manual display configuration, so an unusable mode does not leave the user without a working display.
- Per-display settings for multi-monitor systems.

The UI must distinguish a selected fixed mode from a live VRR operating frequency.

With VRR, the selected display mode defines the usable mode and VRR envelope; the instantaneous refresh can vary during presentation.

This interface remains a product requirement; the Settings → Display & Video application surface and safe user confirmation/revert flow are not yet implemented.

## Operating Rules

1. Discover capabilities before offering choices.
2. Treat the effective driver and display pipeline as authoritative for what can actually be applied.
3. Never infer a universal refresh range from marketing labels or EDID alone.
4. Keep resolution selection and refresh policy related but distinct: not every resolution supports every refresh rate or VRR range.
5. Prefer stable transitions over frequent mode switching.
6. Make automatic behavior explainable and allow the user to override it.
7. Fall back to a known working fixed mode if VRR or adaptive policy cannot be used.
8. Re-evaluate capabilities after hotplug, resume, GPU/session changes, and relevant driver events.
9. Never apply a display configuration without a validated path to restore a working state.

## Multi-Monitor Behavior

Each display has its own capability profile and policy state.

AureaOS should be able to use VRR on one display and fixed refresh on another.

Shared GPU, CRTC, bandwidth, synchronization, and compositor constraints must be considered before applying simultaneous configurations.

AureaOS supports up to four active outputs as a deliberate balance between desktop usability and compositor maintainability. The limit applies to enabled outputs; additional connected displays may be discovered but remain disabled. The rationale and operational rules are documented in [Multi-Monitor Policy](MULTI-MONITOR-POLICY.md).

The implementation must also account for the possibility that different outputs have different capabilities and limitations.

## Implementation Direction

The work is delivered incrementally. Current implementation status and remaining work:

1. **Display identity and output foundations — initial implementation available.** The compositor already provides stable output identities, connector discovery, output registration, removal, and logical layout management.
2. **DRM device and output lifecycle — initial implementation available.** Device discovery, lifecycle integration, output reconciliation, and Wayland output publication are present in the compositor.
3. **Physical display pipeline — source integration present; hardware validation incomplete.** Smithay GLES2/EGL renders the scene through the GBM-backed DRM compositor. The Calloop owner stages native modes, renders the first frame at the detached candidate dimensions, waits for each participating CRTC VBlank, publishes the logical/Wayland candidate, and only then finalizes the KMS rollback targets. Failure and hotplug invalidation abort the complete batch.
4. **Display-manager service — initial provider connected.** `CompositorDisplayManager` implements the shared `DisplayManager` contract and translates opaque `DisplayId` requests into the Calloop-owned KMS configuration queue. The service publishes snapshots and display lifecycle events. It rejects enable/disable transitions until a failure-safe native CRTC lifecycle transaction is implemented; callers must invoke the synchronous contract from a worker thread, never the Wayland event-loop thread.
5. **Capability reporting — API contract defined; provider incomplete.** Discovered modes and connector identity are exposed. Verified VRR, HDR, physical dimensions, and full per-display capability profiles remain unavailable unless the active driver and complete pipeline can prove them.
6. **Fixed-refresh configuration — initial KMS application path connected.** Automatic/manual mode selection uses reported modes and submits the selected fixed mode through the transactional Smithay KMS path. Adaptive policy, live cadence integration, and verified VRR control remain planned.
7. **VRR capability detection — planned.** Detect effective support across the complete display pipeline.
8. **Controlled VRR enablement — planned.** Add VRR only where the complete pipeline supports it and safe transitions can be guaranteed.
9. **Display policy — planned.** Implement context-aware policy, safeguards, and per-display settings.
10. **Validation — required.** Test different drivers, monitors, hotplug, suspend/resume, and multi-monitor configurations.

No specific minimum or maximum refresh rate is guaranteed by AureaOS.

Values such as 1 Hz, 120 Hz, 144 Hz, or 260 Hz are examples only; actual behavior depends on each display, GPU, driver, mode, and connection.

## Logical scaling and coordinate foundation

The compositor now contains an initial, independently testable mathematical foundation:

- `output/scale.rs` represents scale factors as an exact numerator over 120, matching the Wayland fractional-scale convention. It provides checked logical/physical coordinate conversions and extent conversion.
- `output/coordinates.rs` separates global logical coordinates from output-local physical pixels. It defines half-open logical output bounds so adjacent monitor edges have deterministic ownership.
- The foundation includes unit tests for common scale factors, negative coordinates, overflow rejection, and mixed-scale output boundaries.

The rational scale is now also carried as an optional per-output setting in `DisplayOutput`. The output manager can configure it, automatic output placement uses the resulting logical width, pointer bounds use the effective scale, render targets retain the rational value, and Smithay receives a `Scale::Custom` value with a legacy integer advertisement.

Smithay's `wp_fractional_scale_manager_v1` global is now registered, and newly created fractional-scale objects receive a conservative 1.0 initial preference. Output-aware preferred-scale updates are not yet connected. This is **still not end-to-end fractional scaling**: surface-buffer viewport handling, cursor hotspots, clipping, hit-testing, and the actual OpenGL ES renderer must be migrated and tested together. The compositor must not advertise fractional scaling as a completed user-facing feature until those pieces are integrated.

The migration must preserve one invariant: global desktop positions and pointer locations are logical coordinates; each output converts them to its own physical pixel space exactly once. Surface buffers, cursor hotspots, clipping, hit-testing, and rendering must use the same transform and rounding policy.

## Current Status

**Initial DRM and output-management foundations implemented; Display Intelligence remains planned.**

The compositor currently provides:

- DRM device discovery and management.
- Connector and display mode discovery.
- Stable output identities.
- Output registration, removal, and reconciliation.
- Logical output layout.
- Wayland output publication.
- Initial DRM hotplug and session lifecycle integration.

The shared API contracts are present for display modes, capability profiles, VRR ranges, output layout and scale, automatic/manual policy, lifecycle events, and transactional configuration. The initial `CompositorDisplayManager` provider now translates mode, scale, and position requests into the Calloop-owned KMS transaction path. A verified hardware capability provider, application-facing IPC, and end-to-end hardware validation remain outstanding.\n\nThe following capabilities are not yet implemented as complete features:

- Failure-safe enable/disable and reactivation of connected CRTCs through the display-manager API.
- Verified physical DRM/KMS behavior across supported GPUs and monitors; source integration alone is not hardware certification.
- VRR control and verified effective capability reporting.
- Adaptive refresh policy with live compositor cadence and power context.
- Settings → Display & Video interface and safe user confirmation/revert UX.

The existing implementation provides an initial display-management service and transactional fixed-mode path. It must not be confused with complete adaptive display intelligence, verified VRR, full CRTC enable/disable management, or a finished Settings interface.


## Native DRM timing retention (2026-11-27)

DRM discovery now retains the complete list of native connector timings as
pairs with their corresponding `DrmModeInfo` values on
`DrmOutputDescriptor`. The hardware-independent `DisplayOutput` registry
collapses duplicate logical modes rather than rejecting the entire output.
This prevents two timings that map to the same logical width, height and
reported millihertz from making an otherwise usable connector disappear.

`DrmOutputDescriptor::native_mode_for` currently resolves a logical mode to
the first retained native timing that maps to it. This is deterministic but
not a unique identity when multiple native timings collapse to one logical
mode. The current descriptor also retains the preferred native mode for
initial surface creation.

**Still incomplete:** native timing identity is not yet represented in
`OutputMode`; the output manager's mode changes are logical-only and are not
transactionally applied to an existing KMS surface. Do not claim live mode
switching, exact selection among colliding native timings, or rollback support
until that path is implemented and tested. Refresh-rate precision remains
limited by the current integer `vrefresh()` conversion.


## Historical KMS mode staging implementation (2026-11-27)

The following notes describe the superseded custom presentation architecture.
They are retained as migration history only. `DrmSurfaceManager` no longer
exposes `stage_mode()` or `restore_mode()`, and no longer owns either the
KMS presentation backend or VBlank rollback state. Physical timing selection,
GBM swapchain resizing, pending-frame gating and rollback now belong to the
single active `SmithayDrmOutput` presenter. Do not reintroduce the old
OpenGL ES/CPU dual-presenter behavior described in these historical notes.

The current logical/physical transaction gap remains separate: the display
configuration path must defer logical output publication until the Smithay
modeset has completed successfully at the matching VBlank.

## Smithay-owned KMS mode rollback (2026-11-30)

The per-output `SmithayDrmOutput` is the sole owner of physical mode staging,
GBM swapchain resizing, pending-frame state and rollback. It retains the
previous native timing until the owning display transaction is finalized.
A matching VBlank completes the submitted frame and clears that output from
the batch's wait set; it does **not** discard the rollback target. Rendering
or submission failures before a frame is pending still trigger rollback.
A pending frame blocks another modeset or rollback until Smithay confirms
completion.

`SmithayOutputRegistry` owns the multi-output transaction boundary. It tracks
the staged participants, their outstanding VBlanks, and invalidation caused
by hotplug. `staged_mode_batch_ready()` reports readiness only when every
participant has completed its first post-modeset frame and the batch has not
been invalidated. `finalize_staged_mode_batch()` is now an explicit operation:
it verifies readiness and the absence of pending frames, then discards every
presenter's rollback target. VBlank handling deliberately never calls it.

`DrmSurfaceManager` does not stage modes, track pending frames, handle VBlank
or own a presentation backend. It discovers and retains native DRM surfaces
until handoff, records CRTC ownership, preserves recovery metadata if Smithay
construction fails, and performs checked KMS cleanup.

**Integration still outstanding:** no Calloop-owned configuration coordinator
currently retains the detached logical candidate alongside the KMS batch.
Consequently, the new readiness/finalization API is not yet called by a
runtime transaction path, and live physical mode changes are not yet exposed
as a working display-management feature. The coordinator must publish the
matching logical/Wayland state only after every VBlank, call the explicit KMS
finalizer only after publication succeeds, and abort the entire KMS batch if
publication fails. Requests must be serialized on the Calloop owner; the
Wayland event loop must never block waiting for VBlank.

## Two-phase output configuration

The compositor now separates validation from publication for output changes.
`OutputManager::staged_configuration` returns a fully validated candidate
without mutating the live registry or layout. The compositor exposes
`prepare_output_configuration` and `commit_prepared_output_configuration`:
the candidate can be retained while the DRM backend stages the native timing,
submits the matching framebuffer, and waits for VBlank. Only then should the
caller commit the candidate and publish the replacement Wayland output.

The existing `configure_output` convenience method still performs an
immediate logical-only change. It must not be used as the physical modeset
entry point. The staged API and its isolation test are in place, but the
end-to-end request queue from display settings through KMS completion to the
Wayland commit is not yet connected. Until that integration is complete,
physical mode changes must not be advertised as fully transactional.

## Overlapping KMS mode requests (2026-11-30)

The active guard now lives entirely in `SmithayDrmOutput::ensure_mode`.
A different mode cannot replace the retained rollback target while a frame is
pending or another mode transition is staged. Repeating the active native
timing is a no-op; ambiguous logical-to-native timing matches are rejected.

There is no longer a public KMS staging API on `DrmSurfaceManager`: that
manager is deliberately outside the presentation lifecycle. The missing
display-settings request queue and logical Wayland publication transaction
remain separate work.

## Coordinated multi-output candidate publication (2026-11-28)

The output manager now exposes `staged_configurations`, which validates a
batch of changes against one detached manager candidate. Duplicate runtime
output IDs are rejected, and failure on any member discards the entire
candidate without changing the live manager.

The compositor exposes matching batch operations:
- `prepare_output_configurations` prepares the complete candidate without
  changing Wayland-visible state.
- `commit_prepared_output_configurations` installs that candidate and
  performs one Wayland reconciliation for the changed outputs, restoring the
  previous manager if publication fails.
- `render_output_with_target` accepts an explicit, output-checked
  `RenderTarget`. This is the rendering seam required to draw the first
  post-modeset frame using dimensions, scale, transform, and logical origin
  from a detached candidate rather than the still-published output manager.
  It preserves the normal frame lifecycle and refuses a target for another
  output. It does not itself stage KMS or publish the candidate.
- `RenderTarget::from_output_manager` now derives that explicit target directly
  from either the live manager or a detached candidate, including its candidate
  mode, scale, transform, and layout origin. This keeps target construction
  consistent and avoids duplicating output/layout lookup in the transaction
  owner.

This establishes the logical all-or-nothing boundary for a multi-output
request. It does **not** yet coordinate the physical KMS operations: a server
transaction owner must stage every affected surface, render at candidate
dimensions, wait for all corresponding VBlanks, and roll back all staged
surfaces if any member fails or disconnects. The shell-to-compositor request
transport and a concrete implementation of the shared `DisplayManager`
contract are also still absent.

The server retains `PendingDisplayConfiguration` in `WaylandState`.
The DRM event path forwards the exact `OutputId` whose Smithay frame completed,
and the transaction commits its detached logical candidate only when both its
participant set and `SmithayOutputRegistry` report complete VBlank readiness.
Publication failure aborts the complete KMS batch; successful publication is
followed by explicit KMS finalization and public inventory reconciliation.
Output removal invalidates the candidate before teardown, and device removal
invalidates the whole candidate so a surviving subset cannot be committed.

The server-side staging entry point now validates a complete batch against one
detached `OutputManager`, stages changed native modes through
`SmithayOutputRegistry::stage_modes`, and retains all changed logical outputs
separately from the subset that actually needs a KMS VBlank. The first
post-modeset frame is rendered using a `RenderTarget` derived from the detached
candidate, rather than the still-published mode and layout. The entry point
currently supports physical mode changes only on outputs that are already
enabled and have a live Smithay presenter; enable/disable remains on the
hotplug/output lifecycle path.

**Still outstanding:** no external request channel currently invokes this
staging entry point, so display settings cannot yet submit a live request while
the server is running. The implementation also still needs integrated build
and hardware validation; physical mode changes must not yet be advertised as
a complete user-facing feature.

The runtime identity bridge is now present in
`server/display_inventory.rs`. `DisplayInventory` allocates opaque
`DisplayId` values and stores an explicit `OutputId` → `DisplayDescriptor`
mapping. It exposes both lookup directions, preserves IDs while an output
remains registered, removes mappings on disconnect, and publishes
connect/disconnect/capability-change events. IDs are deliberately not derived
from the numeric output ID or physical identity evidence. The inventory is
reconciled from the authoritative compositor output registry after successful
presenter initialization and during output hotplug/removal.

The runtime identity mapping is now consumed by `CompositorDisplayManager`.
Its synchronous public contract submits work to the Calloop owner and waits
for the transaction result on the caller's thread; the Wayland event loop
never waits for VBlank. Mode selection, candidate staging, per-output VBlank
tracking, Wayland publication, KMS finalization, and error propagation are
connected in source. The public bridge deliberately rejects enable/disable
changes until the native CRTC lifecycle has an atomic, failure-safe rollback
path. This implementation still requires integrated CI and physical display
validation.

## Final-state validation for batch changes (2026-11-28)

Multi-output logical staging now applies every requested property to one
detached candidate before checking the active-output limit and logical bounds.
This avoids rejecting a valid atomic replacement merely because an intermediate
request-order state temporarily exceeds the limit (for example, enabling a
replacement monitor before disabling the monitor it replaces). Duplicate IDs,
unknown outputs, unsupported modes, invalid scales, and invalid final bounds
still reject the entire candidate without mutating live state.

A regression test covers replacement at the active-output limit. This remains
a logical staging test; it does not exercise KMS or Wayland publication.
