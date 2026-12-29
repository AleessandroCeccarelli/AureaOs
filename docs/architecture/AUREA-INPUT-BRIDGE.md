<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- AureaOS — Native compositor -->
<!-- Copyright (C) 2026 Alessandro Ceccarelli -->

# Input bridge: input events to the seat

The input stack reports what the hardware did (`InputEvent`, in
`aurea-desktop-api`); the seat (`aurea-wayland`) tells Wayland clients. The
compositor decides in between: `aurea-compositor/src/service/input_bridge/`.

| File | Responsibility |
| --- | --- |
| `port.rs` | `SeatPort`: what the router needs from the seat (`WaylandCoreState` implements it) |
| `pointer.rs` | pointer position, kept over the displays |
| `hit_test.rs` | `window_at`: topmost visible window under a point, with local coordinates |
| `modifiers.rs` | modifier state sent to clients |
| `router.rs` | the decisions for each event |

## Rules

- Pointer motion moves the pointer by its delta over the displays of the
  published layout (logical rectangles, negative positions included; a gap
  between displays of different sizes puts it on the nearest display); the window under it gets pointer focus and the position
  in its own coordinates. Over the empty desktop, nobody has pointer focus.
- Minimized windows and windows on other workspaces are never hit.
- A button press over a window activates it (trusted: it is user input)
  and the keyboard moves to it **before** the client sees the click.
- The keyboard always follows the focused window. After anything that can
  change the focus the compositor loop synchronises it; a surface the seat
  no longer knows leaves nobody with the keyboard.
- Keys go to the seat with their Linux key codes; a change of modifiers is sent
  after the key.
- Scroll: each axis with a finite value is forwarded.
- Touch, tablet and gesture events are reported as `Ignored`.

## Using it

```rust
compositor.publish_displays(&displays, &layout)?; // also sets where the pointer may go
compositor.handle_input(event);                    // from the input backend
// compositor.set_pointer_area(w, h) is only for a single display without a layout
```

## Not yet

- Modifiers follow the default keymap's standard keys, not a real xkb state:
  a layout that remaps modifiers is not followed. Latched modifiers and
  layout groups are not tracked.
- `aurea-input-linux` is not yet connected to `handle_input` (it does not
  build in the cloud sandbox; the connection is a call per message).
- Window placement is still the placeholder 800x600 at (0,0), so windows
  overlap until the placement policy exists.
- Window borders, resize and move grabs, and keyboard shortcuts.
- Cursor image (`set_cursor` is ignored).

## Tests

`aurea-compositor/tests/input_bridge/` (30). The step from `publish_displays` to the pointer's displays is a few lines in `runtime.rs` and is not covered by a test (it needs a bound Wayland socket).
