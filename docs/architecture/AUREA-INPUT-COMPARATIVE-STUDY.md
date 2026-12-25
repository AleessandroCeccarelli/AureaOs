<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Input Architecture — Comparative Notes

**Status:** design guidance. This document does not assert that every listed capability is currently implemented.

AureaOS should use external projects and Linux interfaces as technical references, not as the source of its domain model. The product requirements and public AureaOS contracts determine ownership.

## Required boundaries

- Kernel and device drivers expose physical hardware events.
- libinput and udev provide maintained Linux device interpretation and discovery at the platform edge.
- Aurea Input owns hardware-neutral identity, capabilities, lifecycle and input policy.
- Aurea Session owns seat/device access and pause/resume.
- Aurea Wayland and the reconstructed compositor own protocol resources, focus and delivery to clients.
- Shell and Settings consume public AureaOS APIs.

## Capability requirements

| Area | AureaOS responsibility |
|---|---|
| Keyboard | Stable physical identity, layout-independent key identity, layout symbols, modifiers, locks, function/media keys and localization. |
| Pointer | Device identity, button mapping, motion policy, acceleration and scroll behavior. |
| Touchpad | Tap, click, gestures, natural scrolling, multi-finger and device-specific capabilities. |
| Touchscreen | Contact lifecycle, output mapping, calibration and multi-touch. |
| Pen | Tool identity, pressure, distance, tilt, rotation, buttons and eraser behavior. |
| Tablet Pad | Buttons, rings, strips, focus and lifecycle. |

The current source inventory must establish which capabilities are implemented, which are only modeled and which have no production consumer.

## Decisions for the reconstruction

1. Do not expose platform handles in shared APIs.
2. Do not duplicate device state across the Linux adapter, Input service and compositor.
3. Keep physical key identity independent from localized symbols.
4. Preserve all supported event dimensions; do not silently downgrade pen or touch events to mouse events.
5. Use standard Wayland protocols for client delivery.
6. Do not add a private event transport where a standard interface exists.

The next step is a source-backed inventory, not a broad rewrite or a test campaign.
