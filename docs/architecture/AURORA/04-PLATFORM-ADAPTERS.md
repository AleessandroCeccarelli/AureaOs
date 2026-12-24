<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AURORA Platform Adapters

Adapters connect AureaOS-owned services to the maintained platform substrate.
They are narrow, replaceable boundaries.

## Responsibilities
An adapter may discover devices/capabilities, acquire and release resources,
translate external identifiers/events into AureaOS types, map AureaOS requests
to documented platform operations, normalize errors and report provider health.

An adapter must not own product policy, become a second source of domain
state, expose provider types in public APIs, invent capabilities, or retain
resources after disconnect/shutdown.

## Initial platform providers
- Kernel device interfaces, HID, evdev and udev for device discovery.
- libinput for normalized pointer, touch and tablet event streams where
  appropriate.
- DRM/KMS for physical display configuration and presentation.
- GBM and EGL with the system graphics implementation for buffer allocation
  and rendering context integration.
- libseat/logind for session and device access.
- PipeWire for audio/media transport.
- systemd and D-Bus for selected system-service integration.
- NetworkManager for connectivity.

These are provider mechanisms, not AURORA service owners. Domain contracts
remain independent of provider-specific types and lifecycle.

## Adapter layout
Prefer one adapter module per provider boundary and domain. The existing
`aurea-input-linux` crate is the Linux input provider. Display, session,
graphics and protocol edges belong to focused platform adapters. Separate
crates only when dependency set, lifecycle, privilege or replaceability
justify the boundary.

## Capability negotiation
Adapters report observed capabilities with provenance. The owning service
decides which product behaviors can be enabled. Missing capabilities are
explicit and surfaced to settings/UI.

## Provider replacement
A provider can be replaced without changing domain policy only when it
implements the same contract, preserves valid identity/event semantics,
matches resource cleanup, maps errors/capabilities completely, and passes
contract tests plus recorded hardware validation.


## DRM, session and graphics migration status

The display path is being separated into AureaOS-owned lifecycle and domain
boundaries. The intended ownership split is:

- **Aurea Session** owns the system seat, activation state and device
  registrations. DRM descriptors are opened and closed through this service;
  consumers must release dependent resources before the session registration
  is closed.
- **Aurea DRM** owns canonical device identity and DRM inventory semantics.
  The canonical identity is derived from the kernel device number
  (`st_rdev`), not from the recyclable `/dev/dri/cardN` pathname.
- **Platform discovery adapter** observes udev add/change/remove events,
  filters display-capable primary DRM nodes, and translates them into AureaOS
  device identities and paths. Discovery must not own display policy.
- **Aurea Display/KMS services** will own connector/output topology, modes,
  transitions, presentation readiness and recovery through explicit
  AureaOS contracts.
- **Graphics adapters** acquire GBM/EGL resources from the system graphics
  stack. They report capabilities and resource failures; they do not own
  output policy.

### Current implementation boundary

The repository currently contains the AureaOS session service
(`aurea-session`), DRM identity and inventory services (`aurea-drm`), a runtime
DRM device manager, and a compositor-side session wrapper. The discovered-device inventory implementation (`DrmDeviceRegistry`,
`DrmDeviceInfo` and its typed errors) lives in `aurea-drm`. The former
compositor-side `drm::registry` module has been deleted; all consumers import
the service directly. No compatibility module or Smithay-facing alias is
retained. The inventory owns no descriptors, notifiers or KMS resources. DRM device open
and close are routed through AureaOS session ownership, and device identity
lookup no longer needs Smithay's DRM-node type in the device manager.

This is an incremental migration, **not a completed Smithay removal**. The
compositor's live discovery path still uses Smithay's udev backend and
`DrmNode`; DRM device handles, event notifiers, KMS surfaces/presenters and
GBM integration also still contain Smithay-owned implementation. The current
graphics state therefore has transitional dependencies that must be removed
before the display backend can be called AureaOS-native.

### Required migration sequence

1. Replace the discovery source with the direct `udev` platform adapter.
   Preserve seat filtering, primary-node selection, add/change/remove ordering
   and safe removal after the device node has disappeared.
2. Make `DrmDeviceIdentity` the key used by compositor discovery, device,
   notifier, surface, GBM and renderer registries. Keep device paths as
   discovery metadata only.
3. Replace the Smithay DRM device/notifier wrapper with direct DRM file
   descriptor ownership and an AureaOS event source. Keep libseat registration
   in Aurea Session.
4. Implement AureaOS-owned KMS surface and presentation contracts using the
   maintained DRM userspace/kernel interfaces. Model modeset staging,
   page-flip completion, buffer retirement, rollback and device removal
   explicitly; do not reproduce a generic external compositor framework.
5. Connect GBM/EGL through focused graphics adapters and transfer resource
   ownership to the AureaOS display lifecycle.
6. Remove transitional Smithay imports, features and lockfile entries only
   after every consumer has moved to the new contracts.

No step authorizes reimplementing kernel drivers, Mesa, GBM or EGL. Fedora
continues to provide the maintained platform substrate.
