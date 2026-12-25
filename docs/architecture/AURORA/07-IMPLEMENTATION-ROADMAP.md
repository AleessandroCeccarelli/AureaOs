<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AURORA Implementation Roadmap

This is an architectural sequence, not a delivery-date promise.

## 1. Contract discipline
Define public contracts for each domain. Move identity and policy out of
protocol-specific code. Document lifecycle, errors, cancellation and
capability semantics. Add contract tests with each interface.

## 2. Input completion
- Finish AureaOS-owned identity allocation for physical contacts and devices.
- Separate physical keyboard key identity from layout-dependent symbols.
- Complete keyboard layouts, lock/modifier state, media/system keys and
  configurable shortcut profiles.
- Keep mouse, touchpad, touchscreen, stylus and tablet-pad models distinct.
- Keep Linux provider and desktop protocol adapter outside the domain core.
- Ensure hotplug, reconnect and cancellation cannot leak stale state.

## 3. Display and compositor boundaries
AureaOS owns output identity, geometry, transforms, topology, display policy,
render-scene production, frame scheduling and presentation lifecycle. Linux
DRM/KMS, GBM, EGL and Mesa are low-level providers only. No compositor
framework may own AureaOS display services.

### Native display service sequence

1. **Aurea Session:** retain exclusive ownership of seat activation and
   descriptor registration/open/close.
2. **Aurea DRM:** own canonical device identity and inventory; expose typed
   connector/CRTC/plane identifiers, timings and resource snapshots. Never
   expose framework handles.
3. **Aurea Display:** own logical monitor identity, topology, layout,
   selection policy, scaling and configuration.
4. **Aurea KMS runtime:** the new `aurea-kms` service owns per-output frame\n   sequencing, page-flip matching, scanout retirement and modeset transaction\n   progression. Next add the Linux DRM UAPI executor for resource discovery, atomic property
   validation/commit, page-flip completion, scanout buffer retirement,
   rollback and hot-unplug directly against the Linux DRM UAPI.
5. **Aurea Graphics:** own GBM/EGL resource lifetime and renderer capability
   negotiation while using Fedora's Mesa implementation.
6. **Aurea Compositor:** submit AureaOS render scenes and frame requests to the
   presentation service; it must not own KMS object lifecycle or duplicate
   display policy.
7. Inventory and remove obsolete compositor API references, dependency wiring, generated
   implementation modules. Do not retain aliases, wrappers or compatibility
   metadata and documentation. Do not recreate a generic external compositor framework under AureaOS names.

Current state: session and device identity/inventory foundations exist. `aurea-kms` now\ncontains backend-neutral transaction and per-output frame lifecycle state.\nThe Linux DRM resource scanner and session-descriptor adapter now use\ndirect drm-rs interfaces. Atomic commit, page-flip event delivery, buffer\nallocation and compositor integration are not yet implemented. In addition,
`aurea-drm` now has backend-neutral resource observation contracts. The live
The former compositor implementation has been removed. The current compositor crate is empty;
service inventory and native reconstruction are the next steps.
therefore **not complete**. No build, test, CI or hardware qualification is
claimed by this roadmap update.

## 4. Runtime composition and supervision
Initial service registration, dependency validation, deterministic startup
ordering, readiness states, startup rollback and reverse-order shutdown now
exist in aurea-runtime. Next integrate the runtime with the actual desktop
composition root, then add health reporting, cancellation propagation,
resource supervision and bounded event delivery. Avoid a global event bus for
latency-critical paths.

## 5. Remaining domains
Align Clipboard, Notifications, Power, Text, Color, Capture, Appearance,
Storage, Media and Security with the same API/implementation/adapter pattern.
Remove duplicate state and transitional facades only after all consumers use
the owning service.

## 6. Qualification
Update deterministic contract and lifecycle tests as architecture changes.
Perform hardware validation and record exact hardware, source commit,
configuration and observed behavior. CI is not a substitute for physical
verification. ISO creation and release qualification are later gates, not
prerequisites for this architecture work.


## Native desktop composition architecture references

The next source-level architecture decisions are tracked in:
- [Desktop Composition — Module Boundaries and Manager Ownership](28-DESKTOP-COMPOSITION-MODULE-BOUNDARIES.md)
- [Display — DRM/KMS Resource Ownership and Teardown](29-DISPLAY-DRM-KMS-RESOURCE-OWNERSHIP.md)

These contracts must be reviewed before implementing the composition root,
session coordinator or Display integration. The current native compositor
crate remains an empty boundary; no implementation or qualification is
claimed.
