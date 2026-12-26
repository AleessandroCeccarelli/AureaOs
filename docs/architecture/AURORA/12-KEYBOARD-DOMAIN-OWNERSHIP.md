<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Keyboard Domain Ownership and Boundary Audit

**Status:** architecture audit with initial contract corrections applied; aggregate manager contract documented; runtime event wiring is not claimed.
**Scope:** shared keyboard contracts, hardware-neutral Input services and Linux keyboard adapter.
**Reviewed revision:** `d0565e13636467809fdc6dbf05b183964cdd1263`.

## 1. Domain placement

Keyboard is a first-class subdomain of Input. Its implementation is split by portability, not by product ownership:

- `aurea-desktop-api::input::keyboard` defines stable public contracts and semantic values.
- `aurea-input::keyboard` owns hardware-neutral keyboard policy and logical state.
- `aurea-input-linux::keyboard` owns Linux-specific decoding, XKB and native keyboard lifecycle adaptation.
- Shell and Human Interfaces render settings and prompts; they do not own keyboard state or decode native events.
- Shortcut policy/authorization remains a separate system policy concern. Keyboard supplies normalized input; it must not execute privileged actions itself.

The Linux directory is an adapter for the Keyboard domain, not a second independent keyboard service.

## 2. Current ownership inventory

| Concern | Current owner | Boundary |
|---|---|---|
| Physical identity and semantic key event types | `aurea-desktop-api::input::keyboard` | Public, backend-neutral |
| Key meaning and modifier snapshot | Public API; populated by Linux XKB adapter | Public values must not expose XKB internals |
| Physical evdev-to-HID mapping | `aurea-input-linux::keyboard::hid_usage` | Linux-only |
| Per-device held-key ownership and logical seat aggregation | `aurea-input::keyboard::seat` | Hardware-neutral |
| User layout catalogue, selection and acknowledgements | `aurea-input::keyboard::layout` | Hardware-neutral |
| XKB catalogue, compilation and state | `aurea-input-linux::keyboard::xkb` | Linux-only |
| Native key registry and ordered seat routing | `aurea-input-linux::keyboard` | Linux-only orchestration |
| Keyboard event projection | `aurea-input-linux::keyboard::meaning` | Linux adapter to public event |
| Layout application runtime | `aurea-input-linux::keyboard::layout_runtime` | Platform runtime |
| Guided geometry identification state | `aurea-input::keyboard::identification` | Hardware-neutral policy |
| Physical geometry detection | `aurea-input-linux::keyboard::geometry` | Linux-only decoding |
| Layout picker and identification UI | Shell / Human Interfaces | Presentation only |
| Session, libinput and Calloop lifecycle | Input platform/session lifecycle | Must coordinate Keyboard, not own its policy |

## 3. Audit findings and dispositions

### 3.1 Native evdev type leaks through the shared API

The current public `KeyboardKeyObservation` contains `evdev_key_code: u32`, and the public `KeyboardGeometryDetector` accepts that value. This makes a Linux input namespace part of a supposedly backend-neutral contract.

The Linux geometry detector currently compares evdev values 44 and 86 to distinguish ANSI and ISO. That mapping belongs in the Linux adapter. The shared observation should carry a neutral physical-key identity (or an explicitly unknown value), not an evdev number.

**Disposition:** corrected. `KeyboardKeyObservation` now carries `Option<PhysicalKeyIdentity>`. The neutral assistant accepts only that identity; evdev translation remains outside the shared API. Unknown identities remain unknown.

### 3.2 Identification lifecycle uses reusable device identity

The neutral `KeyboardIdentificationAssistant` and public identification prompt currently identify the target with `InputDeviceId`. The ordered keyboard event path already carries generation-scoped `DeviceInstanceId`.

A delayed event or disconnect from an old device generation must not complete or cancel identification for a reconnected device that reuses the same runtime ID.

**Disposition:** corrected. The active prompt and assistant now use `DeviceInstanceId`; a stale disconnect from a previous generation cannot cancel a newer identification flow. Persistent device/profile identity remains separate.

### 3.3 Layout policy: seat-wide for the first implementation

The logical seat owns one XKB state and one modifier state. The selected layout therefore applies to every physical keyboard attached to that seat. A per-device override would be misleading without independent per-device XKB state and explicit modifier/event arbitration.

**Disposition:** corrected. `KeyboardLayoutSelection` now contains only the active seat layout. Per-device layouts are deferred as a future architecture extension, not exposed as a dormant API field.

### 3.4 Keyboard manager is not yet a defined aggregate

`KeyboardLayoutService` is a layout service, not a general keyboard manager. The Linux event processor and layout runtime are separate platform components. There is no approved aggregate manager contract that owns device inventory, seat state, identification, layout selection and lifecycle coordination as one authority.

**Required correction:** define the manager's responsibilities and dependency direction before creating it. It must coordinate domain services without duplicating their state, owning libinput/XKB directly in the neutral crate, or absorbing shortcut authorization and text-input composition.

## 4. Target dependency direction

```text
aurea-desktop-api / input / keyboard
             ^                 ^
             |                 |
     aurea-input          aurea-input-linux
   keyboard policy       Linux keyboard adapter
   seat/layout state     evdev + XKB + event runtime
             ^                 ^
             |                 |
        Shell/UI         Linux input ingress
       presentation      libinput/session source
```

The neutral Keyboard domain must not depend on Linux, libinput, evdev, XKB, Calloop, Wayland or Shell. The Linux adapter may depend on the shared API and neutral Input services. The Session Lifecycle Manager may coordinate suspension/resumption, but it must call the keyboard boundary rather than take ownership of keyboard internals.

## 5. Manager boundary to define later

A future Keyboard manager may provide one stable entry point for domain operations, but its contract must be specified before implementation. At minimum, the design must distinguish:

- device inventory and generation lifecycle;
- logical seat key ownership;
- layout catalogue, selected layout and acknowledged changes;
- physical keyboard identification/profile;
- event publication and consumer subscriptions;
- suspend/resume participation;
- settings snapshots for Shell.

It must not duplicate state already owned by the services listed in section 2. Shortcut binding storage/execution, IME/compose, text commitment, and platform session descriptor ownership remain separate domains.

## 6. Ordered remediation

The aggregate contract and its ownership constraints are now documented in [Keyboard Manager — Aggregate Contract and Ownership](30-KEYBOARD-MANAGER-AGGREGATE-CONTRACT.md).

1. Resolve the single seat-state ownership transfer between the neutral domain and Linux router.
2. Define generation-safe keyboard device/profile projection using the existing Input lifecycle authority.
3. Define the real ordered consumer and semantic event delivery handoff.
4. Implement the aggregate facade over existing services without duplicating their state.
5. Add the narrow Session participation boundary only after the Input platform lifecycle owner is identified.
6. Only after Keyboard is closed, return to the Session Lifecycle Manager and coordinate its explicit suspend/resume hooks.

No build, tests, CI or hardware validation are claimed by this audit.