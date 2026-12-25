<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Input Precision Requirements

**Status:** product and service requirements; current implementation coverage must be established by the repository inventory.

## Keyboard

- Preserve physical key identity separately from layout symbols.
- Support international layouts, input sources, modifiers, lock states, function keys and media/system keys.
- Keep layout and localization policy in Aurea Input.
- Provide guided keyboard identification and manual layout selection.

## Pointer and touchpad

- Keep per-device identity and preferences.
- Define button mapping, acceleration, scroll scaling and natural direction in hardware-neutral contracts.
- Distinguish tap, physical click, multi-finger gestures and high-resolution scroll events.
- Ensure one-finger tap behavior and pointer focus are explicit product requirements.

## Touchscreen and pen

- Preserve contact identity and lifecycle.
- Preserve pen tool identity, pressure, distance, tilt, rotation and button state.
- Keep calibration and output mapping per device.
- Do not silently convert pen or tablet-pad capabilities into mouse events.

## Tablet Pad

Buttons, rings and strips require explicit device capability, state, focus, lifecycle and Wayland client-delivery contracts before they can be exposed in Settings.

## Implementation boundary

The Linux adapter translates libinput/udev data. Aurea Input owns hardware-neutral policy. Session owns access and lifecycle. Wayland/compositor integration owns seat and client delivery. No public API should expose backend handles or protocol resource objects.

The previous compositor implementation has been removed. Historical implementation notes do not establish current support. See the root roadmap for the inventory and reconstruction sequence.
