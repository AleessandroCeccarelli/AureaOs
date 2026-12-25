<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Input Event Lineage

**Status:** target ownership contract, to be reconciled with the current source during the repository inventory.

## Ownership

AureaOS owns the meaning, identity, lifecycle and policy of input events. Linux remains the hardware and driver foundation. The Linux adapter translates libinput/udev events into hardware-neutral Aurea Input contracts. Wayland delivery is owned by the AureaOS Wayland/compositor integration, not by the hardware-neutral input domain.

No application, Settings panel or hardware-neutral manager may depend on a libinput handle, Linux input-node name, kernel event number or Wayland protocol resource.

## Event flow

1. Kernel drivers expose device capabilities and events.
2. The Linux input adapter discovers devices and translates platform events.
3. Aurea Input assigns stable device identity, normalizes capabilities and applies device policy.
4. The session service owns device access and pause/resume lifecycle.
5. The Wayland/compositor integration routes accepted events to the appropriate seat and focused client.
6. Shell and Settings consume public AureaOS contracts, not backend handles.

This flow is the target architecture. The complete production path is not yet established in the current repository.

## Keyboard requirements

Preserve physical key identity separately from layout-dependent symbols. Support compact and full-size keyboards, international layouts and input sources, modifiers and lock states, function keys, media/system keys and keyboard identification. Keyboard layout and localization policy belongs to Aurea Input, not a hardcoded Linux backend.

## Pointer, touch and tablet requirements

Keep mouse, touchpad, touchscreen, gesture, pen and tablet-pad capabilities distinct while exposing normalized events. Pen identity, pressure, distance, tilt, rotation, buttons and tablet-pad controls must be represented without leaking backend-specific handles into public APIs.

## Reconstruction order

1. Inventory current input crates, public types, event producers and consumers.
2. Record ownership and cleanup for every connected device class.
3. Define hardware-neutral event and capability contracts.
4. Keep libinput/udev translation in the Linux adapter.
5. Define seat and protocol delivery in the Wayland/compositor boundary.
6. Reconcile documentation with source before any verification campaign.

Do not assume historical event paths remain implemented after the compositor removal.
