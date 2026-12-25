# SPDX-License-Identifier: GPL-3.0-or-later

# AureaOS — Input Event Lineage and Backend Independence

**Status:** architecture contract for the next Input extraction step  
**Scope:** keyboard, mouse, touchpad, touchscreen, tablet tool and tablet pad  
**Compatibility rule:** preserve the current Linux input-provider path while moving ownership into AureaOS

## 1. Objective

AureaOS must own the meaning, identity, lifecycle and policy of input events. Linux remains the initial hardware and driver foundation; libinput remains the initial device-interpretation backend; legacy compositor backend remains the current Wayland/compositor adapter.

These are replaceable implementation boundaries, not the public architecture of AureaOS. No application, settings panel or hardware-neutral manager may depend on a legacy compositor backend type, a libinput handle, a Linux input-node name or a kernel event number.

The design must support future backends without changing desktop policy or application contracts. This includes a future backend with richer device metadata, a direct HID-capability source, a different kernel, or a non-Linux platform. Those are extension points, not a reason to write replacement drivers now.

## 2. End-to-end ownership

The intended path is:

1. **Hardware and firmware** — physical device reports, firmware features and hardware timestamps where available.
2. **Operating-system driver layer** — Linux kernel drivers and input subsystems currently expose device nodes and events.
3. **Discovery/backend adapter** — udev and libinput currently discover devices, interpret quirks and produce backend-native events.
4. **Aurea Input ingress** — assigns backend/session identity, resolves the active device generation, timestamps and sequences events, and converts native values into typed Aurea contracts.
5. **Aurea Input core** — owns device inventory, capability truth, settings, gesture recognition, mappings, button state, contact/tool state, policy and cleanup.
6. **Compositor adapter** — currently translates Aurea decisions to legacy compositor backend seat and protocol operations. It owns protocol focus and surface validity, not hardware identity or desktop policy.
7. **Wayland clients and AureaOS applications** — receive protocol events and use stable Aurea application APIs; they never see backend handles.

Only stages 2, 3 and the current part of 6 should need replacement when the platform evolves. The core and application contracts must remain stable.

## 3. Event identity: four different concepts

Do not collapse these identities:

- **Physical identity:** privacy-preserving stable identity, only when evidence is reliable; used for saved preferences. It is not required for a device to work.
- **Runtime device identity:** backend instance + backend-local device key. It is unique only within one running backend.
- **Connection identity:** runtime device identity + monotonically increasing generation. Every reconnect creates a new generation.
- **Event identity:** connection identity + per-device sequence number, with an optional frame/group identifier.

The existing `BackendInstanceId`, `DeviceRuntimeKey` and `DeviceInstanceId` types establish the first runtime boundary. The registry now validates the current generation. The next implementation must carry the captured connection identity with each queued event; looking up the current generation later using only a reused device number is insufficient because it can accidentally bless an old queued event.

A sequence number is monotonic within one connection, not globally across boots. It detects duplicate, reordered or missing backend deliveries where the backend permits that conclusion. It must not be used as a physical identity.

## 4. Event envelope contract

Every event entering the AureaOS-owned pipeline should carry, directly or through an immutable envelope:

- backend instance and connection generation;
- event sequence and optional frame/group sequence;
- source clock domain and normalized monotonic timestamp;
- device family and typed payload;
- provenance/quality flags for values that are estimated, synthesized or unavailable.

Do not fabricate hardware timestamps. Preserve the source timestamp and clock domain when available; separately provide a normalized monotonic timestamp for ordering and gesture timing. Wall-clock time must never drive input ordering.

The envelope must be owned data. It must not contain a legacy compositor backend event, libinput device handle, raw pointer into backend memory, Wayland object or borrowed kernel buffer.

Aurea Input should expose distinct payload families rather than one generic motion event:

- keyboard key transitions, repeat information and physical key identity;
- pointer motion, raw/unaccelerated motion, physical button code and scroll axes;
- touchpad contact and gesture phases with finger counts and frame boundaries;
- touchscreen contact IDs, coordinates, pressure and contact lifecycle;
- pen tool proximity, tip, buttons, pressure, tilt, distance, rotation and eraser state;
- tablet-pad buttons, rings, strips and dial controls as separate event types.

Optional fields remain optional. Unknown physical codes and future payload extensions must be preserved or safely ignored without corrupting known state.

## 5. Lifecycle and stale-event barriers

The device lifecycle is a transaction, not just an inventory notification.

### Connect

1. Backend announces a candidate device.
2. Aurea Input validates the backend session and assigns a new connection generation.
3. It snapshots verified capabilities and stable identity evidence.
4. Managers initialize state against the new connection identity.
5. The compositor adapter updates seat membership and protocol resources.
6. The device becomes dispatchable only after registration succeeds.

### Disconnect, reclassify or backend restart

1. Stop accepting new events for the retiring connection generation.
2. Insert a lifecycle barrier in the same ordered event stream.
3. Cancel active gestures, contacts, pen proximity, key/button latches and repeat state belonging to that generation.
4. Release protocol state while the relevant seat is still valid.
5. Remove device-specific settings handles and backend resources.
6. Retire the generation; any later event carrying it is rejected.
7. A replacement device receives a new generation even if the kernel sysname or backend-local ID is reused.

Cleanup must be idempotent. A duplicate remove, late event or partial backend failure must not resurrect state or release a newly connected device's keys/buttons.

The current registry generation check is a useful guard, but it is not sufficient until event ingress captures the generation once and dispatch validates that same captured value immediately before applying policy or protocol effects.

## 6. Ordering, frames and backpressure

Input ordering is observable behavior. The pipeline must define:

- FIFO ordering per device connection;
- explicit frame boundaries for multi-contact touch and tablet data;
- ordering between device events and lifecycle barriers;
- bounded queues with a documented overflow policy;
- cancellation/release behavior when a queue or backend fails;
- no silent loss of key-up, button-up, touch-up or pen-out transitions.

Coalescing is allowed only for event classes where intermediate samples are explicitly disposable, such as selected high-rate pointer motion samples. Never coalesce across a button/key transition, touch frame boundary, gesture phase, tool proximity transition or device lifecycle barrier.

If the backend cannot guarantee a timestamp or sequence property, mark it unknown rather than inventing certainty.

## 7. Device families and feature completeness

Keyboard is not a special case outside the model. It needs the same backend/session identity, connection generation, pressed-key cleanup and source-scoped state as pointing hardware.

Mouse support must preserve auxiliary physical buttons, high-resolution scroll, horizontal axes, raw motion and per-device acceleration capabilities.

Touchpad support must preserve live capability discovery, tap/click behavior, multi-finger gestures, disable-while-typing/trackpointing and device-specific profiles without assuming every device supports every feature.

Touchscreen support must preserve stable contact lifecycles, coordinate transforms, output mapping, calibration and multi-touch frames.

Pen and tablet support must distinguish tablet device, tool and pad. Tool pressure/tilt/distance/rotation and pad buttons/rings/strips are not interchangeable. Pairing a pad with a pen requires verified physical grouping, never matching names alone.

The current legacy compositor backend TabletPad event-surface gap remains a separate capability blocker. Do not report pad rings/strips/buttons as supported until a complete event, focus, lifecycle and protocol path exists.

## 8. Backend abstraction and future platform growth

Define a narrow Aurea-owned backend contract around discovery, capability snapshots, event streams, configuration requests and lifecycle barriers. Backend implementations may include:

- current Linux udev + libinput adapter;
- a future Linux adapter for capabilities libinput does not expose, provided it has a documented ownership and security boundary;
- future platform-specific backends.

Do not make the core depend on evdev, HID raw reports, udev properties, libinput quirks or vendor database formats. Such data belongs in backend adapters and versioned metadata providers. Keep manufacturer quirks separate from user preferences and retain provenance, schema/version and licensing details for imported metadata.

A richer backend must not silently override the authoritative live capability snapshot. Vendor/model databases may enrich device descriptions but cannot claim a feature is currently usable without backend evidence.

## 9. Security, privacy and trust boundaries

- Treat all device names, vendor strings, model metadata and raw reports as untrusted input.
- Never expose serial numbers or raw HID reports to ordinary clients by default.
- Keep stable physical identifiers privacy-preserving and scoped to the purpose of persistent preferences.
- Do not let an application forge backend identity, device generations or physical events.
- Keep privileged device access in the backend process/service; ordinary apps consume compositor/desktop APIs.
- Validate lengths, ranges, timestamps and capability combinations at ingress.
- A backend crash or restart invalidates its session identity and every device generation it owned.

## 10. Migration sequence

1. **Inventory and ownership audit:** map keyboard and pointing event paths, device stores, state cleanup and legacy compositor backend-only imports. Do not move working behavior blindly.
2. **Identity propagation:** capture backend/session and connection identity at device discovery; stamp events at ingress; reject stale generations at dispatch. Cover keyboard as well as pointing devices.
3. **Typed event envelope:** introduce Aurea-owned event types and clock/sequence/frame metadata in the technology-independent API.
4. **Adapter split:** keep libinput/legacy compositor backend conversion in the Linux/compositor adapter; move normalization and policy into Aurea Input.
5. **Family completion:** complete touchscreen and pen/pad paths, including the TabletPad upstream gap, without weakening current device support.
6. **Alternative backend seam:** prove the same core contract can be fed by a second synthetic/test backend before considering a real alternative backend.
7. **Hardware validation:** validate keyboard, mouse, touchpad, touchscreen, pen and pad independently, then hotplug, suspend/resume, VT switching, multi-device and multi-monitor behavior.

Do not start a wholesale legacy compositor backend replacement. Keep the current adapter operational until each boundary is migrated and verified. Do not run broad build/test or hardware cycles as a substitute for this source-level extraction work; validation belongs after the implementation slice is coherent.

## 11. Acceptance criteria for the next code slice

- An event retains the connection identity captured when it entered Aurea Input.
- A disconnect/reconnect with the same backend-local key rejects all old-generation events.
- Keyboard and pointing devices use the same identity/lifecycle principles.
- Lifecycle barriers cannot be overtaken by queued device events.
- Pressed keys/buttons, touch contacts, gestures and pen proximity are cleared only for the retiring generation.
- No Aurea core/API type imports legacy compositor backend, libinput, udev or Wayland object types.
- Existing device settings and hardware behavior remain unchanged during this extraction.
- The current Linux/legacy compositor backend path remains available as the compatibility adapter.
