<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- AureaOS — Wayland Services -->
<!-- Copyright (C) 2026 Alessandro Ceccarelli -->

# Seat: keyboard and pointer delivery

`aurea-wayland/src/seat/` delivers input to clients. The compositor owns focus
policy and hit testing; the seat only delivers.

## What the compositor calls (`WaylandCoreState`)

| Call | Effect |
|---|---|
| `set_keyboard_keymap(xkb_text)` | keymap (xkb text v1, at most 1 MiB) as an unlinked file, sent to every bound keyboard |
| `set_seat_capabilities(caps)` | advertises pointer and/or keyboard; a keyboard is refused until a keymap exists |
| `set_keyboard_repeat(rate, delay)` | `repeat_info` (version 4+) |
| `set_keyboard_focus(surface)` | `leave` on the old surface, `enter` + `modifiers` on the new one |
| `keyboard_key(time, key, pressed)` | to the focused client only |
| `keyboard_modifiers(state)` | the compositor's xkb state, sent when it changes |
| `set_pointer_focus(surface, x, y)` | `leave` / `enter` |
| `pointer_motion`, `pointer_button`, `pointer_axis` | to the focused client; version 5 `frame` after each |

## Rules

- A capability is advertised only after the compositor connected its event
  path. Touch is never advertised; `get_touch` is a protocol error.
- Events go to the client that owns the focused surface, never to others.
- Every key press and button press records its serial for
  `xdg_activation_v1`: a token request citing it is trusted for ten seconds.
- A destroyed surface drops focus silently; a disconnected client's objects
  and surfaces are forgotten.
- The keymap file has no name on disk (created `0600` in `XDG_RUNTIME_DIR`
  and unlinked at once).

## Not done

- Touch, `wl_pointer.set_cursor` (accepted, ignored: the compositor draws its
  cursor), relative pointer, pointer constraints, `wp_cursor_shape_v1`.
- Pressed keys are not listed in `wl_keyboard.enter` (sent empty).
- Nothing calls these functions yet: the input integration
  (`aurea-input-linux`) must feed `WaylandCompositorService`.
- Capabilities, keymap, focus, keys, modifiers and pointer events are tested
  with a real `wayland-client` in `tests/protocol/`; logic in `tests/seat/`.
