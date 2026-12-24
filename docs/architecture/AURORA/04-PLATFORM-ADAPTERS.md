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
