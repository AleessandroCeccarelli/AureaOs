<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS — Keyboard Hardware and Special Input Policy

## Purpose

AureaOS must support ordinary keyboards and keyboards that expose dedicated system or media controls. This policy is part of the desktop input foundation, not a late shell enhancement.

The target includes desktop USB keyboards, laptop built-in keyboards, Bluetooth keyboards, compact layouts, international layouts and devices with vendor-specific keys. Hardware capabilities vary; AureaOS must detect and handle what a device actually exposes rather than assume every keyboard has the same keys.

## Input classes

The input architecture must distinguish these classes:

1. **Text and navigation keys:** printable keys, modifiers, function keys, navigation cluster and keypad.
2. **Desktop shortcuts:** deliberate key combinations owned by the shell or compositor.
3. **Media controls:** play/pause, stop, previous track, next track and other standard transport controls.
4. **Audio controls:** volume up, volume down and mute.
5. **Display controls:** screen brightness up/down and, where exposed, display switching or related controls.
6. **Keyboard hardware controls:** keyboard backlight toggle/up/down and device-specific illumination controls.
7. **Text and composition controls:** dedicated emoji key, compose/input-method keys and keys that invoke text-entry assistance.
8. **Vendor-specific controls:** extra keys exposed by a device which do not have a portable standard meaning.

A laptop's Fn key is not guaranteed to be visible to the operating system. Firmware may translate Fn combinations into standard key events, expose a vendor event, or handle the operation internally. AureaOS must not assume that Fn itself can always be intercepted.

## Architecture boundaries

Keep hardware input separate from command execution:

- **Backend/device layer:** discovers keyboards and receives raw evdev/libinput events, including device identity and hotplug/removal.
- **Key normalization layer:** maps supported hardware events into stable AureaOS semantic input actions. It must preserve the distinction between physical key events, XKB keysyms and layout-dependent text.
- **Keyboard policy and shortcut resolver:** decides whether an event belongs to the focused Wayland client, a global shortcut, or a system-control action. Application shortcuts remain with the focused client.
- **Desktop command coordinator:** dispatches semantic actions to the appropriate service. It must not implement audio, display, media-session or text-input functionality itself.
- **System services:** own the actual operation: audio service for volume/mute, display/power service for panel brightness, keyboard-device service for keyboard illumination, media-session routing for transport controls, and shell/text-input integration for the emoji picker.
- **Shell presentation:** provides user-visible feedback and settings for supported controls without making the compositor depend on UI implementation details.

Keep each layer small and single-purpose. Do not place hardware-specific tables, service operations and keyboard event filtering in one large keyboard handler.

## Standard Emoji hardware key

The dedicated Emoji control is not a Logitech-only feature. The USB HID Usage Tables define Consumer Page (0x0C), usage 0x0D9, **Invoke/Dismiss Emoji Picker** (HUTRR101). The Linux HID input layer maps this usage to the standard evdev keycode `KEY_EMOJI_PICKER` (0x249). AureaOS must consume that semantic key through the normal Linux input/libinput path; it must not identify the feature by Logitech vendor/product IDs or by a printed keycap label.

The key may be absent, may be exposed only through a vendor-specific report, or may be translated by firmware. Support is therefore capability-based: handle `KEY_EMOJI_PICKER` when the kernel exposes it, and do not claim that every Emoji-labelled key is standardized. Vendor-specific fallback mappings belong in a separate, documented compatibility layer and must never guess from device identity alone.

The same picker must also be available through the default global shortcut `Super+.` (Super+Period). Both entry points dispatch one shell-owned semantic action, **ToggleEmojiPicker**. The picker should open only when a text-entry context can accept insertion; otherwise it may offer browsing/copying without injecting text into an unrelated surface. Press/repeat events must not open multiple instances. A key release must be consumed consistently when its press was consumed.

The picker is an AureaOS shell surface, not a keyboard-driver feature. It should provide emoji search/categories/recent items and, as the media pipeline is integrated, GIF and sticker discovery. Selection must insert through the focused Wayland text-input path where supported; clipboard insertion is a controlled fallback, not the primary architecture. The same shell surface and action are used by dedicated hardware keys and the keyboard shortcut.

## Expected behavior

| Hardware action | Semantic destination |
|---|---|
| Volume up / down / mute | Audio service |
| Play / pause / stop | Active media-session service |
| Previous / next track | Active media-session service |
| Screen brightness up / down | Display or power service |
| Keyboard backlight toggle / up / down | Keyboard-device service, when supported |
| Dedicated emoji key | Shell emoji picker, when text input permits |
| Layout and compose keys | XKB/input-method path |
| Unknown or unsupported special key | Safe fallback; do not invent an action |

A system action must not be advertised as working until its destination service exists and the end-to-end behavior is tested. If no suitable device or service is available, fail safely and avoid swallowing unrelated input.

Brightness of the display and brightness of the keyboard are separate controls and must never be conflated.

## Device and layout compatibility

- Use the Linux input stack for device discovery and hardware events; use XKB for keyboard layouts, key symbols and modifier interpretation.
- Support device hotplug and removal without leaving stuck keys, modifiers or consumed shortcut state.
- Do not assume a US layout or hard-code printable characters from physical key positions.
- Keep physical key identity, XKB keysym and resulting text as distinct concepts.
- Handle key press, release and repeat consistently. A consumed press must have a coherent release path; repeat must not repeatedly trigger one-shot desktop actions.
- Support multiple simultaneously connected keyboards and track per-device state where required.
- Treat vendor-specific keys as optional capabilities. Unknown events must not crash the compositor or be misinterpreted as ordinary text.
- Do not promise support for a hardware feature that firmware handles internally and does not expose to the operating system.

## Num Lock default

**Implementation status:** implemented in compositor source.

The current compositor initializes Num Lock as enabled, restores the saved value after an XKB layout change, and persists physical-key toggles through `keyboard_num_lock_store.rs` to the per-user `keyboard-num-lock.conf` file. The store uses bounded, atomic same-directory replacement and restrictive file permissions. Three focused persistence tests are present in source; this documentation review did not execute them or verify the behavior on physical keyboards.

- Num Lock is enabled by default when the AureaOS keyboard session is initialized.
- The physical Num Lock key remains available and toggles between numeric keypad input and its standard navigation behavior.
- Applying a keyboard layout must preserve the user's saved Num Lock choice; the saved state is re-applied after the keymap is replaced.
- This default does not imply that every keyboard exposes a physical Num Lock LED. Hardware indicators are supported only when the device/backend exposes them.
- An explicit user change made with the physical Num Lock key is saved in the per-user `keyboard-num-lock.conf` preference and restored at the next keyboard-session initialization.

## Configuration and user experience

The future keyboard settings area should expose, as the corresponding services become available:

- active layout and input sources;
- layout switching and compose/input-method behavior;
- repeat delay and repeat rate;
- shortcut reference and, later, safe user remapping;
- supported special-key behavior;
- keyboard illumination controls only when the hardware exposes them.

The emoji key should invoke the AureaOS emoji picker through a shell command, not inject an arbitrary character or depend on a particular keyboard vendor.

## Validation requirements

Validation must cover both resolver logic and service integration:

- ordinary typing, modifiers, navigation and keypad;
- at least two different XKB layouts, including non-US behavior;
- media, volume and brightness events using synthetic input events;
- keyboard backlight events separately from display brightness;
- dedicated emoji action and behavior when text input is unavailable;
- press/release/repeat handling, including held keys;
- two keyboards connected at once, hotplug and device removal;
- unknown and vendor-specific events;
- missing or unavailable target services;
- no accidental interception of application-level shortcuts.

Hardware testing on representative physical devices is still required. Synthetic tests prove event handling, not that every laptop firmware or keyboard exposes a given feature.

## Implementation rule

This document defines the broader keyboard hardware compatibility target. The Num Lock behavior above has a source-level compositor implementation; the other hardware-control and vendor-specific capabilities remain subject to their individual implementation and verification status. Introduce semantic actions and service contracts incrementally, only when the receiving service is real. Keep the keyboard event path focused on input routing and never turn it into a collection of direct hardware-control operations.

## Explicit form-factor, lock-state and function-key coverage

The compatibility target includes compact/mini keyboards (including 60%, 65% and 75% layouts), tenkeyless (TKL), full-size keyboards with numeric keypad, laptop-integrated keyboards, and external USB, Bluetooth or receiver-based keyboards. These labels describe physical arrangements, not different text-input protocols. AureaOS must use the capabilities and key events actually exposed by the device; a compact keyboard may omit a dedicated key or layer it behind an Fn combination, and firmware may consume Fn internally.

Lock and modifier state must be handled independently of the physical form factor:

- Caps Lock, Num Lock and Scroll Lock state, including layout changes, device reconnects and session restoration where the platform exposes the state;
- Shift, left/right Ctrl, left/right Alt, AltGr/LevelThree, Super/Meta and Compose;
- consistent key-down, key-up and repeat handling, including cancellation of held state on device removal or session deactivation;
- standard function keys F1–F12 and any additional function keys exposed by the device;
- navigation, editing, keypad and system keys, including Print Screen, Pause/Break, Insert, Home, End, Page Up/Down and Menu where present.

Caps Lock must be a real lock state, not inferred from the current text casing. Layout switching must preserve lock/modifier correctness and must not strand a logically pressed key. Physical key identity remains separate from the active XKB symbol and produced text. Where a physical LED is exposed, the backend may synchronize it with the corresponding lock state; absence of an LED must not disable the software state.

Compact layouts are not to be treated as incomplete or unsupported keyboards. If firmware exposes a layered key as a standard key event, AureaOS handles that event normally. If the Fn layer is consumed internally and never reaches Linux input, AureaOS must not claim it can remap or intercept that layer.

Acceptance coverage must include representative mini/compact, TKL, full-size and laptop keyboards; Caps Lock and all exposed lock indicators; F-key and special-key routing; Italian and at least US English/German layouts; dead keys, AltGr and Compose; and multiple keyboards connected concurrently. Synthetic tests validate routing and state transitions, while physical tests validate actual firmware and key exposure.
