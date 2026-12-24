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
Make output identity, geometry, transforms and topology AureaOS-owned. Separate
scene/window policy from display hardware mechanics. Define rendering,
frame-scheduling and presentation contracts with explicit resource ownership
and recovery.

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
