<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Keyboard Event Contract

**Date:** 25 December 2026  
**Status:** public semantic types, generation-scoped physical-key ownership, Linux key registry, seat router, ordered XKB event processor, event-driven keyboard-layout coordinator and processor-level suspend/resume boundary are implemented. Live input-loop wiring, platform session suspend/resume orchestration and device re-enumeration after resume remain outstanding. Keymap replacement preserves Caps Lock, Num Lock and Scroll Lock.

## 1. Purpose

Define one public keyboard model that separates:

1. the physical key that was actuated;
2. the logical meaning produced by the active layout and keyboard state;
3. the current modifier/lock state;
4. the device and event lifecycle needed to process input safely.

The contract must not expose evdev numbers, XKB keycodes, keysyms, libinput objects or Wayland protocol types as universal AureaOS identity.

This document defines the target contract and migration rules. The first public API slice is implemented in `aurea-desktop-api/src/input/keyboard/event.rs`; it does not yet claim end-to-end event integration.

## 2. Current source facts

- Public `InputEvent::KeyboardKey` currently contains `key_code: u32`; its documentation says codes retain the Linux input-event namespace at the Linux adapter boundary.
- The Linux normalizer copies `event.key()` directly into that field.
- `KeyboardSeatState` tracks held keys per generation-scoped `DeviceInstanceId`; the seat key is now either a standardized `PhysicalKeyIdentity` or a device-generation-scoped opaque unmapped token.
- `aurea-input-linux::XkbKeyboardState` translates evdev code to XKB code with the Linux +8 offset, resolves keysym and UTF-8 text, and exposes effective modifier state.
- `XkbModifierSnapshot` already models Shift, Control, Alt, Logo, Caps Lock, Num Lock, LevelThree and LevelFive. This is useful implementation state, not the public neutral contract.
- `KeyboardLayoutService` owns available layouts, active selection, pending requests and application results. XKB compilation remains in the Linux adapter.
- The current normalized keyboard event does not carry a modifier snapshot, lock state, repeat classification or a distinct logical symbol/text result.

Therefore this work is a contract separation and integration task, not a rewrite of the existing XKB implementation.

## 3. The four distinct layers

### 3.1 Physical key identity

A physical key identity describes the physical control/position, not the character it currently generates.

Target public value:

- `PhysicalKeyIdentity`
  - standardized physical usage page;
  - standardized physical usage identifier;
  - identity scheme/version.

Use a HID Usage identity when the backend can map the physical key reliably. This gives AureaOS a technology-neutral physical reference for common keyboard keys.

Important restrictions:

- An evdev code is not itself a universal physical identity.
- An XKB keycode is not a physical identity.
- A keysym or Unicode character is never a physical identity.
- Do not fabricate a HID usage for an unmapped key.
- Unknown/unmappable physical keys must remain explicitly unknown to the public contract; retain native codes only in backend-private diagnostics where needed.
- Device identity and physical-key identity are separate: two keyboards can have the same physical key identity.

The mapping table and its provenance belong to the Linux adapter. The public contract owns the meaning and versioning of the standardized identity scheme.

### 3.2 Logical key meaning

A physical key is interpreted using the active layout, variant, options and current modifier state.

The neutral event should distinguish:
- a semantic non-text key (Escape, Enter, arrows, function keys, navigation keys, media/system action where recognized);
- an optional Unicode scalar produced for a simple character;
- optional committed text produced by the text-input/compose path;
- an optional dead-key/compose state indicator where the input method pipeline requires it.

Do not expose an XKB keysym integer as the only logical meaning. Keep any XKB keysym and raw keymap data inside the Linux/XKB adapter. A Unicode scalar is not a substitute for named non-text keys, and a single key event does not always commit text.

Text composition and IME/preedit remain a separate Text Input/Input Method concern. The keyboard event can reference or deliver committed text only where the contract explicitly defines that stage; it must not pretend every key press yields a character.

### 3.3 Modifier and lock state

Expose semantic state, not XKB bit masks or modifier indices.

Minimum named state:
- Shift;
- Control;
- Alt;
- Logo/Super;
- Level 3 (commonly AltGr);
- Level 5;
- Caps Lock;
- Num Lock;
- Scroll Lock.

Represent depressed, latched and locked components separately where the backend can distinguish them. Also expose the effective state used to interpret the current key. Do not infer lock state solely from the last key pressed: query/reconcile the active keymap state.

Unknown or layout-specific modifiers must not be silently mapped to a wrong standard modifier. Preserve extensibility through a versioned semantic extension mechanism, not public XKB names or bit positions.

### 3.4 Event transition

A keyboard transition must identify:
- source device instance and event sequence (existing envelope lineage);
- physical key identity, if known;
- press or release;
- repeat classification (initial press, repeat, release);
- modifier snapshot after the transition;
- optional logical meaning resolved against the active keymap;
- monotonic event timestamp.

Repeat is not a second physical key-down. It is a repeated logical action associated with a key already held. The contract must preserve this distinction so the seat does not acquire duplicate physical ownership.

## 4. Device, seat and layout semantics

- Each physical keyboard has independent device lifecycle and held-key ownership.
- The logical seat aggregates keys across attached keyboards. A key remains logically held until its final physical holder releases it or is disconnected.
- Device removal must synthesize releases only for keys still logically held after removing that device; the existing `KeyboardSeatState` behavior is the starting point.
- Layout selection policy must explicitly support the product decision between one seat-wide layout and per-device overrides. The existing `KeyboardLayoutSelection.device_override` field suggests an override, but precedence, persistence and UI semantics are not yet established.
- The active keymap is associated with a keyboard interpretation context. Do not accidentally apply one keyboard's per-device override to another keyboard.
- A keymap change while keys are held needs a defined boundary: release/reconcile old logical state, install the new keymap, restore supported lock state, then resume interpretation. Never reinterpret an already-held physical key silently under a new layout.
- Session suspend/resume and hot-unplug must clear stale pressed state and re-query/reconcile lock state where supported.

## 5. Special and media keys

Function keys, navigation keys, system keys and media controls must be represented as semantic key/action identifiers, not as localized text labels.

- Function keys retain distinct identities (F1…Fn where reported).
- Navigation keys retain distinct semantic identities (Home, End, PageUp, PageDown, arrows, Insert, Delete).
- Media keys retain distinct actions (play/pause, stop, next/previous, volume, mute) when the hardware/backend reports them.
- System keys retain distinct actions (power, sleep, wake and vendor/system usages) only when exposed and authorized by the platform.
- Unknown vendor usages remain unknown/vendor-scoped. Do not guess their meaning from a translated label.
- Key labels shown in Settings are localized by Human Interfaces; the underlying semantic identifiers are locale-independent.

## 6. Ownership

| Concern | Owner |
|---|---|
| Physical identity contract and semantic key identifiers | Shared AureaOS Input API |
| evdev-to-physical-usage mapping and provider event decoding | `aurea-input-linux` |
| XKB catalogue, keymap compilation and XKB state machine | Linux keyboard adapter |
| User layout choice, pending request and apply result | `aurea-input::KeyboardLayoutService` |
| Per-device held-key ownership and logical seat aggregation | `aurea-input` |
| Modifier/lock semantic snapshot exposed to consumers | Input contract; populated by keyboard adapter |
| Text composition, IME and committed/preedit text | Text Input / Input Method service |
| Shortcut policy and action authorization | AureaOS shortcut/application policy services |
| Keyboard identification prompt state | `aurea-input::KeyboardIdentificationAssistant` |
| Popup, layout picker, labels and user interaction | Shell / Human Interfaces |
| Wayland key delivery and protocol serial/state requirements | Wayland/Compositor service |

The Shell must not link to libinput, evdev or XKB implementation types. The compositor must not become the authority for layout preferences or device configuration.

## 7. Event pipeline

Target flow:

```text
Linux kernel / HID
  -> libinput provider event
  -> Linux adapter captures native event and device lineage
  -> Linux adapter maps native key to AureaOS physical identity
  -> Input service updates per-device held-key state
  -> selected layout/keymap resolves logical meaning and modifiers
  -> Input emits ordered semantic keyboard transition
  -> shortcut/text policy consumers receive the appropriate semantic event
  -> Wayland service delivers the protocol-level key state to focused client
```

The exact order between logical seat aggregation and keymap state updates must be fixed in the implementation contract so duplicate presses from multiple keyboards do not advance modifier state twice. A physical transition is applied once to the relevant keyboard state; the logical seat emits only the corresponding aggregate transition.

## 8. Migration plan

1. Add neutral contract types alongside the current event type; do not immediately rename or reinterpret the existing `key_code`.
2. Add a Linux-only mapping layer from evdev codes to standardized physical usages. Unknown mappings stay unknown.
3. Move/encapsulate `KeyboardSeatState` from Linux-numbered `u32` keys to physical identities, preserving multi-keyboard ownership semantics.
4. Adapt the existing XKB result into neutral logical meaning and semantic modifier snapshots. Keep raw XKB types private to the adapter.
5. Define per-device/seat layout precedence and keymap-change reconciliation before connecting Shell settings.
6. Replace legacy Shell-to-compositor keyboard/settings wiring with narrow Input service contracts under AURORA.
7. Remove the legacy `InputEvent::KeyboardKey.key_code` only after all consumers have migrated. Do not keep two competing authoritative keyboard paths indefinitely.

## 9. Keyboard hardware coverage

The shared keyboard contract is intended to cover the full range of physical devices without vendor-specific assumptions:

- Integrated laptop keyboards, including compact layouts and Fn-layer keys.
- Basic wired USB keyboards and standard Bluetooth keyboards.
- Compact, tenkeyless, full-size, ergonomic and split keyboards, plus standalone numeric keypads.
- Function rows and F1–F24, navigation/editing keys, keypad keys, language/input-source keys and international layouts.
- Standard HID Consumer Control actions such as media playback, volume, browser navigation, calculator, brightness and keyboard illumination when actually exposed by the device/provider.
- Dedicated, programmable, macro and vendor-defined controls when their usage is reported and mapped; unknown usages remain identifiable as vendor-scoped values rather than being guessed.
- Wireless keyboards with battery reporting, backlight, ambient/proximity sensors, multi-host switching and Fn-lock only when each feature is confirmed by a descriptor or authorized provider.

The API now also exposes `KeyboardDeviceProfile`, `KeyboardFormFactor`, `KeyboardConnection` and `KeyboardFeature`. The profile separates physical shape, observed connection and verified optional features. A missing feature means unconfirmed, not automatically unsupported. Vendor/product IDs are identification hints only.

For Logitech MX Keys-class devices, the baseline path is ordinary HID keyboard input plus standard Consumer Control usages. Media/function-row actions are mapped when the device exposes them. Fn-layer behavior and host switching may be handled internally by the keyboard and may not appear as separate host events. Logitech-specific controls must use an optional, permission-scoped vendor extension; the standard keyboard must remain fully usable without it. No model-specific capability is asserted until it is observed from the connected device.

## 10. Implemented public API slice

The shared API now defines `PhysicalKeyIdentity`, `KeyboardKeyMeaning`, `KeyboardMediaKey`, `KeyboardModifiers`, `KeyboardModifierState` and `KeyboardEvent`. These types are re-exported from `aurea_desktop_api::input::keyboard`. Physical identity is explicitly the HID Usage page/usage pair; construction rejects zero page or usage. Unknown identity and logical meaning remain optional rather than guessed. The modifier snapshot separates depressed, latched, locked and effective semantic states.

This is a contract-only slice: the legacy `InputEvent::KeyboardKey { key_code }` and Linux normalizer are intentionally unchanged until the backend can map physical usages reliably and all event consumers are migrated. The current XKB adapter still provides effective modifier state and keysyms/text, but does not yet populate this neutral event. No second runtime event stream has been introduced.

## 11. Acceptance criteria for a future implementation phase

- No public AureaOS keyboard contract requires an evdev or XKB integer.
- Laptop, USB, Bluetooth, receiver-based, compact, full-size, ergonomic and numeric-keypad devices use the same event pipeline.
- Optional controls are exposed only when reported; vendor/model names never imply capabilities.
- Standard Consumer Control keys work without a vendor extension.
- Physical key identity remains unchanged when the selected layout changes.
- The same physical key can produce different logical symbols/text under different layouts without changing its physical identity.
- Modifier and lock snapshots are semantic and correct for supported layouts, including AltGr/LevelThree.
- Caps Lock and Num Lock survive keymap replacement when the new keymap supports the corresponding lock semantics.
- Repeats do not create duplicate physical key ownership.
- Two keyboards holding the same key do not produce premature logical release.
- Hot-unplug/session loss cannot leave stuck modifiers or keys.
- Function/media/system keys are distinct semantic actions where the provider exposes them; unknown usages are not guessed.
- Shell displays localized names but sends locale-independent identifiers.
- Build, tests and hardware verification are a separate later phase and remain disabled until explicitly authorized.

## 12. Explicitly unresolved decisions

- Whether the HID Usage Tables namespace needs an explicit version field in the public value.
- Whether a fallback physical-position namespace is required for keys without a HID usage mapping.
- Per-seat versus per-device default layout policy and persistence behavior.
- Whether modifier snapshots are emitted on every key transition or as a separate state-change event with a revision.
- Which semantic media/system key set is included in the first contract version.
- How text-input compose/IME state is correlated with the originating physical key event.

No implementation or validation claim should be inferred from this proposal.


## 13. Implemented Linux physical-identity mapping slice

The module `aurea-input-linux/src/keyboard/hid_usage.rs` maps a conservative set of standard Linux evdev keyboard codes to USB HID Keyboard/Keypad Usage Page 0x07. The mapper covers common alphanumeric keys, modifiers, function keys, keypad keys, navigation keys and selected international keys. It returns `None` for unsupported, vendor-specific or non-keyboard controls rather than deriving identity from a character or keysym.

The mapper is exposed as `physical_key_identity_from_evdev`. It is intentionally not wired into the legacy `InputEvent::KeyboardKey { key_code }` normalizer yet: the event contract still needs device lineage, repeat classification and a populated semantic modifier snapshot before it can become the authoritative keyboard event. Consumer Control actions remain outside this keyboard usage-page mapper and require their own explicit semantic mapping.


## 14. XKB semantic projection slice

The Linux XKB adapter now exposes a semantic modifier snapshot that queries depressed, latched, locked and effective components independently. Named modifiers are resolved through the active keymap, including Shift, Control, Alt, Logo, LevelThree and LevelFive; Caps Lock, Num Lock and Scroll Lock are represented in the corresponding semantic state. This avoids publishing XKB bit masks in the shared API.

A separate keysym projection maps common navigation, editing, lock, function and keypad keysyms to `KeyboardKeyMeaning`, falling back only to a valid non-control Unicode scalar. Unknown keysyms remain unclassified. These helpers are adapter-level building blocks; the legacy normalized keyboard event is not yet replaced, and repeat/device-seat aggregation remains a subsequent integration step.


## 15. Shared keyboard-event projection

The Linux adapter now provides `to_aurea_keyboard_event`, which combines the already-resolved XKB keysym, the conservative evdev-to-HID physical mapping, the caller-supplied timestamp and transition state, the repeat classification and the semantic modifier snapshot into the shared `KeyboardEvent` contract. The helper is deliberately pure: it does not mutate XKB state, own per-device held keys or decide whether a press is a repeat. Those responsibilities remain with the ordered Input/seat integration layer. The legacy `InputEvent::KeyboardKey` path remains active until that owner can replace it atomically.


## 16. Generation-scoped keyboard seat ownership

`KeyboardSeatState` now keys physical ownership by `DeviceInstanceId` rather than the reusable session-scoped `InputDeviceId`. This aligns seat ownership with the connection lineage already attached to `InputEventEnvelope`: a reconnect creates a distinct owner, and a delayed event from an older generation cannot release or mutate the replacement device's held keys.

The existing multi-keyboard aggregation, repeat classification, unmatched-release handling and deterministic disconnect-release behavior are retained. The subsequent neutral-key ownership refinement is documented in section 17. The Linux normalizer and event delivery path have not yet been migrated.


## 17. Neutral physical-key ownership in the seat

`aurea-input::KeyboardSeatState` no longer stores Linux-shaped `u32` key codes. Its `KeyboardSeatKey` accepts either a known HID physical identity or an opaque unmapped token scoped to one `DeviceInstanceId`. Known physical identities aggregate across keyboards regardless of layout; unmapped tokens remain independent per physical connection and are never guessed to be HID usages.

The seat rejects an unmapped token presented under a different device generation. Disconnect returns only keys whose final owner disappeared, and snapshots are deterministic. This is a hardware-neutral state model only: Linux ingress, XKB projection and the legacy `InputEvent::KeyboardKey` normalizer have not yet been integrated with it.

## 18. Linux unmapped-key identity registry

Before the Linux adapter can feed `KeyboardSeatState`, it must translate each native key transition into a `KeyboardSeatKey`. Known evdev keys use the conservative HID mapper directly. An evdev key with no reliable HID mapping receives a backend-private opaque token.

The Linux-only `LinuxKeyboardKeyRegistry` owns this translation state:

- Registry entries are keyed by the complete `DeviceInstanceId`, never by reusable `InputDeviceId`.
- For an unmapped key, the first press allocates a monotonically increasing per-device-generation token. A repeated press returns the existing token.
- Release resolves the token assigned to the matching press and then removes the held-key entry. A release without a matching press returns no identity and must not allocate one.
- The allocation counter is not reset when an individual key is released, so tokens are not recycled during that device generation.
- The registry retains the evdev-to-seat-key association for every held key, including keys with a known HID identity. Device removal returns those pairs in deterministic evdev order so the consumer can reconcile XKB and seat state before clearing the generation. The allocator state is then retired; a reconnect starts a new registry scope.
- Counter exhaustion fails closed; the registry must not wrap and silently reuse a token.
- The seat still scopes every unmapped token by `DeviceInstanceId`; the registry does not make unmapped keys equivalent across devices.

This registry is a Linux adapter detail because only that layer knows evdev codes. It does not own XKB state, classify logical repeat policy, aggregate seat ownership, or publish evdev values. The caller must serialize transitions for each device and call removal on the matching lifecycle event.

The registry is a mapping primitive only. Its disconnect result supplies the native keycodes needed for ordered XKB release reconciliation, but it does not itself mutate XKB or seat state. It does not yet connect the legacy normalizer to the semantic event stream. That integration must wait until the ordered ingress consumer can apply device lifecycle, XKB transitions and seat ownership exactly once.

## 19. First runtime integration policy: one XKB state per logical seat

The first end-to-end keyboard integration uses one XKB state machine per logical seat and one active seat keymap. This is an explicit initial policy, not a claim that per-device layouts are impossible.

The ordered consumer applies each native key transition in this order:

1. Validate the envelope's DeviceInstanceId against the active device lifecycle.
2. Resolve the evdev code through LinuxKeyboardKeyRegistry, preserving the device-generation-scoped key identity.
3. Apply the physical transition to KeyboardSeatState.
4. Update the seat's single XkbKeyboardState only for KeyboardTransition::Pressed and KeyboardTransition::Released.
5. For Repeat, SuppressedPress and SuppressedRelease, do not mutate XKB state. A repeat may read the current symbol using the non-mutating lookup path.
6. Emit a semantic event only for transitions that the consumer's delivery contract defines as logical seat transitions. Suppressed physical transitions remain ownership bookkeeping, not duplicate logical key events.

This means two physical keyboards holding the same standardized HID key produce one logical down and one logical up. The first owner causes the XKB down; intermediate owner changes do not mutate XKB; the final owner release causes the XKB up.

On device removal, the consumer first obtains the registry's (evdev keycode, KeyboardSeatKey) pairs, then removes that device from KeyboardSeatState. Only identities returned as final logical releases are sent to the seat XKB state as releases. The registry and device generation are then retired. This order prevents a disconnected keyboard from leaving a logical key or modifier stuck, and prevents a non-final owner removal from releasing a key still held by another keyboard.

The seat XKB state is not one XKB instance per physical device. It is the authority for logical interpretation under the active seat keymap. Per-device XKB state and layout overrides are not part of this first integration because their interaction with seat-wide modifiers, duplicate physical keys and layout changes has not yet been specified. The existing device_override API field must not be interpreted as proof that this runtime policy already exists.

The initial coordinator must own or exclusively coordinate the registry, seat state and XKB state on the same ordered input-consumer execution context. It must not be placed in the legacy normalizer, and it must not create a second authoritative event stream alongside InputEvent::KeyboardKey.

## 20. Ordered Linux keyboard seat router

The Linux adapter now provides LinuxKeyboardSeatRouter as a transition coordinator. It owns the LinuxKeyboardKeyRegistry, the neutral KeyboardSeatState and the mapping from each logically held seat key to the evdev code that caused its initial logical press.

For each ordered physical transition, the router returns the seat transition and an optional LinuxKeyboardXkbAction:

- Pressed returns one XKB Update(Pressed) action and records the originating evdev code.
- Released returns one XKB Update(Released) action using the evdev code recorded at the initial logical press, even if a different physical keyboard was the final owner to release the same HID identity.
- Repeat returns a non-mutating ReadRepeat action using the original logical keycode.
- SuppressedPress and SuppressedRelease update only physical ownership and return no XKB mutation.
- UnmatchedRelease and invalid key scope never mutate XKB.

On device removal, the router drains that generation's native-to-seat mappings, removes its ownership from the neutral seat and returns XKB releases only for keys that lost their final owner. Returned actions are sorted by evdev code for deterministic reconciliation.

The router does not own or call XkbKeyboardState. The ordered consumer must apply every returned action exactly once to the single seat XKB state before publishing the corresponding semantic transition. This keeps FFI/XKB ownership outside the ownership router and makes the transition plan independently reviewable. The legacy normalizer and InputEvent::KeyboardKey path are still unchanged; this router is not yet wired into runtime delivery.

## 21. Ordered keyboard event processor

The Linux adapter now provides LinuxKeyboardEventProcessor as a consumer above LinuxInputIngress. It owns one LinuxKeyboardSeatRouter and one caller-supplied XkbKeyboardState for the logical seat. The processor is deliberately separate from LinuxInputBackend: Calloop/libinput dispatch remains a source boundary, while the owner of the event loop decides where to invoke the serial consumer.

The processor consumes InputEventEnvelope<LinuxInputMessage> in ingress order:

- DeviceAdded activates the exact DeviceInstanceId generation.
- KeyboardKey samples are rejected if their generation has not been activated. The router classifies the physical/seat transition; only a returned XKB action mutates or reads the seat XKB state.
- Logical press/release and repeat results are converted through to_aurea_keyboard_event using the post-transition semantic modifier snapshot.
- Suppressed physical transitions do not produce duplicate logical events.
- DeviceRemoved retires that generation through the router and applies every final-owner XKB release. The caller supplies a timestamp in the same monotonic input-clock domain for these synthetic release events.
- Non-keyboard input payloads are left for their existing consumers.

Semantic output is returned as InputEventEnvelope<KeyboardEvent>, preserving the source generation, ingress sequence and frame lineage. For a disconnect-generated release, the removal envelope's lineage is retained. The processor does not publish to a channel or mutate the legacy normalizer; its owner controls delivery and migration cutover.

The processor accepts an already-compiled XkbKeyboardState. Keymap selection, replacement and lock-state preservation remain owned by the keyboard-layout lifecycle and must be coordinated before runtime wiring. No default layout is silently chosen by this processor.

## 22. Keymap replacement and lock-state continuity

`LinuxKeyboardEventProcessor` now exposes a guarded keymap replacement operation. A replacement is accepted only when its compiled `KeyboardLayoutId` exactly matches the requested layout and the logical seat has no held keys. A pending layout request must therefore wait for the seat to become quiescent; the active keymap is never swapped underneath held keys.

Before replacing the state, the processor snapshots the old XKB state's locked Caps Lock, Num Lock and Scroll Lock modifiers. It restores those semantic lock states into the replacement keymap before making the replacement authoritative. The lock mapping is resolved by modifier name in each compiled keymap rather than reusing raw modifier indices from the old keymap.

This operation is intentionally a boundary primitive, not a complete layout-change scheduler. The owner of `KeyboardLayoutService` must compile the requested keymap, wait until the logical seat has no held keys, invoke replacement, and only then acknowledge the corresponding request. A rejected replacement must leave the previous XKB state and active layout unchanged.

Suspend/resume follows the same safety rule: stop accepting key samples, reconcile/disconnect device generations so the logical seat has no held keys, rebuild the XKB state from the selected layout, restore supported lock state, then resume ingress. This document does not claim that suspend/resume wiring is implemented yet.


## 23. Event-driven keyboard layout runtime

The Linux adapter now provides `LinuxKeyboardLayoutRuntime` as a separate coordinator between `KeyboardLayoutManager` and `LinuxKeyboardEventProcessor`. It subscribes to layout requests and is polled by the same serial event-loop owner that consumes ordered input envelopes. It does not own libinput, Calloop dispatch, the XKB state machine or user preference storage.

The runtime contract is:

1. Subscribe to the layout service before accepting user selections.
2. Drain available `KeyboardLayoutChange` notifications without blocking and retain them in request order.
3. Consider only the head request. Later requests cannot overtake it.
4. If the logical seat still has held keys, leave the active keymap untouched and return to the event loop. Do not sleep, spin or block waiting for releases.
5. Once the seat is quiescent, compile the requested layout from the installed XKB data and convert it into a stateful XKB instance.
6. Ask `LinuxKeyboardEventProcessor` to replace the keymap. The processor remains the authority for the quiescent-seat guard and lock-state continuity.
7. Acknowledge the exact request ID with success only after replacement succeeds. Compilation or replacement failure is acknowledged as `BackendFailure`; the previous active keymap remains authoritative.
8. Remove the request from the runtime queue only after the service accepts its acknowledgement.

The event-loop owner must call `poll` after processing each ordered input envelope and whenever it wakes for other work. This makes the last key release a natural opportunity to apply a pending layout, without introducing a second thread or a blocking wait.

Requests are processed FIFO. This preserves the service's ordered acknowledgement semantics when a user changes their selection several times while keys are held: each accepted request is applied and acknowledged in order, and the final acknowledged selection is the final active selection. A request failure does not silently become success and does not mutate the active selection.

The runtime is an integration component, not yet a claim that Shell settings, persistence, the Linux ingress event loop or suspend/resume are wired to it. The caller must keep input consumption and runtime polling on the same serialized processor owner. No build, test or CI validation is claimed for this implementation slice.


## 24. Keyboard processor suspend/resume boundary

The ordered keyboard processor now exposes an explicit suspend/resume boundary:

- `suspend` first closes the keyboard-sample gate. Subsequent keyboard samples are ignored until resume succeeds; device-added and device-removed lifecycle envelopes continue to be accounted for.
- Every currently active device generation is removed from the seat router. The router returns only final-owner XKB releases, so duplicate physical ownership across keyboards is reconciled without releasing a key that another device still owns.
- The returned XKB release actions are applied to the existing seat state before suspension completes. This clears depressed/latched key state while retaining the XKB locked modifier state for continuity.
- Device generations remain in the processor's active-device set unless normal lifecycle removal arrives. The backend/session owner remains responsible for actually suspending descriptors, unregistering its event source, and later re-enumerating devices where required.
- `resume` accepts a newly compiled XKB state only when its layout matches the last confirmed active layout. The existing guarded replacement restores supported Caps Lock, Num Lock and Scroll Lock state before reopening the keyboard-sample gate.
- A failed keymap compilation or replacement leaves the processor suspended. It must not accept keyboard samples with an unrebuilt state.

`LinuxKeyboardLayoutRuntime` now coordinates this boundary: it suspends the processor, compiles the currently confirmed layout on resume, and reopens processing only after successful replacement. It refuses to apply queued layout requests while the processor is suspended; those requests remain FIFO-queued and are considered after resume.

This is deliberately not a claim that the native session or Calloop backend is suspended/resumed by these methods. The platform lifecycle owner must order operations as follows: stop/unregister native input dispatch; suspend the processor and reconcile held keys; perform the session/device transition; recreate or re-register the backend and process fresh device lifecycle generations; compile/restore the confirmed keymap; resume the processor; then resume ordered event delivery. The exact native session callback contract and device re-enumeration wiring remain a separate integration block.

No build, tests or CI were run for this change.
