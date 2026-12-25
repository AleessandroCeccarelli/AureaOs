<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Wacom and Tablet Integration on Linux

**Status:** hardware integration requirements for the future AureaOS input stack.

## Ownership

Linux kernel drivers and HID expose tablet hardware. The Linux input adapter uses maintained interfaces to discover devices and translate events. Aurea Input owns hardware-neutral tool identity, capabilities, pressure, distance, tilt, rotation, button and pad-state models. Aurea Session owns device access and lifecycle. Wayland/compositor integration publishes standard tablet protocols to applications.

## Required pen capabilities

- Stable tablet and tool identity.
- Pen, eraser and other tool types.
- Pressure and distance.
- X/Y tilt and rotation where hardware reports them.
- Tip and barrel buttons.
- Per-device calibration and output mapping.
- Explicit lifecycle for tool proximity, contact and removal.

## Required Tablet Pad capabilities

- Button identity and press/release state.
- Ring and strip identity, position and source.
- Association with the correct tablet/tool and seat.
- Focus and client delivery according to the applicable Wayland tablet protocol.
- Correct disconnect and session teardown behavior.

## Constraints

Do not claim a tablet feature is supported solely because a device is detected. Each capability needs a complete event, policy, lifecycle and client-delivery path. Do not replace missing pad events with synthetic mouse events. Keep vendor-specific quirks in narrow Linux device profiles and keep public APIs vendor-neutral.

## Next steps

Inventory the current input crates and Linux adapter, map the event surface available from the selected Linux interfaces, then define missing Aurea Input contracts. Physical hardware verification belongs to the later, explicitly authorized verification phase.
