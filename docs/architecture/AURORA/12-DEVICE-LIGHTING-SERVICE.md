<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AURORA Device Lighting Service

## Status

**Status:** public hardware-neutral Rust contract created. No Linux provider,
device discovery, runtime registration, settings UI, OSD integration or
hardware support is implemented by this change. No build or test was run.

## Ownership

Device Lighting is the sole AureaOS authority for peripheral illumination:
keyboard backlights, per-key and zoned RGB, mouse/headset/controller lighting,
mousepads and compatible light strips.

Input remains the owner of keyboard identity, input events, layout and input
policy. It may publish verified device metadata, but it does not issue lighting
commands. The compositor, Shell and Settings are consumers; none owns lighting
state or talks directly to peripheral protocols.

The service is exposed by the dependency-free Rust crate
`aurea-device-lighting`. The current public API contains:
- opaque lighting endpoint identity and broad device kind;
- positively observed capabilities and logical zones;
- typed enable, brightness, color, effect and restore-default commands;
- read-back snapshots and provider-neutral errors;
- a provider boundary for platform implementations.

## Provider rules

1. A provider reports only capabilities confirmed by a descriptor or a
   successfully queried device interface.
2. Vendor/product IDs and marketing names may assist identification; they
   never authorize a capability or command.
3. Standard interfaces are preferred where they actually expose the required
   controls. Vendor-specific protocols belong in isolated providers with
   explicit device matching and permission checks.
4. Unknown controls remain unavailable. Never send guessed vendor commands.
5. The provider validates every command against the current profile and
   device state. Device removal invalidates the endpoint and pending work.
6. Unsupported features are reported as unsupported; no fake software-only
   state is presented as hardware state.
7. The service must not depend on Input, Shell, compositor or a particular
   Linux device library.

## Hardware coverage target

- Laptop keyboard backlights, including firmware/platform-controlled devices.
- Basic USB and Bluetooth keyboards when they expose a controllable interface.
- Wireless receiver devices only to the extent their actual interface is
  observable and supported.
- Gaming keyboards with whole-device, zone or per-key RGB when the provider
  can address those controls.
- Other compatible peripherals through the same provider contract.

A keyboard may expose input events but no lighting control interface. That is
normal and must not be treated as a failure of Input.

## Logitech MX Keys-class devices

The service does not assume that a model name guarantees a controllable
backlight interface. Brightness, proximity/ambient behavior, battery state and
host switching are exposed only if the connected device/provider can verify
and operate them. No proprietary Logitech protocol is claimed by this API.

## Required future integration

1. Inventory Linux interfaces and existing AureaOS device/session ownership.
2. Implement narrowly scoped providers for verified standard/platform
   interfaces; keep vendor protocols isolated.
3. Register providers and endpoint lifecycle with AURORA runtime.
4. Add Settings controls and Shell OSD as clients of the service API.
5. Add device-removal, permission, capability and error handling.
6. Only after architecture reconstruction is complete, authorize validation
   and real hardware qualification.

No build, test, CI, ISO or hardware campaign is authorized by this document.
