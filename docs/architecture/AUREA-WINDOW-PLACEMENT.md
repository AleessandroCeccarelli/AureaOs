<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- AureaOS — Native compositor -->
<!-- Copyright (C) 2026 Alessandro Ceccarelli -->

# Window placement

Where a window appears when it first becomes visible.
Code: `aurea-compositor/src/service/window_bridge/placement/` and `place.rs`.

## Policy

1. **First window**: centred in the work area of the display the pointer is on.
2. **Next windows of the same application** (same `app_id`): offset 30 px down
   and to the right of the previous one. When the offset window would leave the
   work area, the cascade starts again at the work area's top-left corner. When
   the last window of an application closes, its next window is centred again.
   Windows without an `app_id` share one cascade.
3. **Size**: the size the client set with `xdg_surface.set_window_geometry`;
   else the size of the first buffer it committed; only for a client that gives
   neither, 60% of the work area capped at 1280x800. Kept within the client's
   minimum and maximum (`xdg_toplevel.set_min_size` / `set_max_size`, zero
   meaning no limit) and never larger than the work area. So a file manager
   that draws a 900x600 window opens at 900x600.
4. **Dialogs** (`xdg_toplevel.set_parent`, parent a toplevel of the same
   client): centred on the parent window, kept inside the work area. Dialogs do
   not take part in the cascade.
5. A window hidden and shown again keeps where it was.

## How the information arrives

`aurea-wayland` reports `XdgToplevelEvent::Mapped { surface, info }` with
`ToplevelMapInfo { app_id, parent, size, minimum_size, maximum_size }` taken
at the commit that makes the window visible (`size` is the client's window
geometry, or else its buffer's size in pixels; buffer scale is not yet
supported, so a scaled buffer reports its pixel size). `WindowBridge::process` turns it
into a `PlacementRequest` and `surface_mapped_placed` places the window before
mapping it.

| File | Responsibility |
|---|---|
| `request.rs` | what the client said; the constants (30 px, 60%, 1280x800 cap) |
| `size.rs` | `choose_size` |
| `position.rs` | `centered`, `cascade_position`, `dialog_position` |
| `cascade.rs` | which applications have windows open and where the last went |
| `place.rs` | applying the placement when a window becomes visible |

## Related change: `xdg_wm_base` is now advertised

The xdg-shell implementation existed but the global was never created, so no
client could open a window. `WaylandCoreState::initialize` now advertises
`xdg_wm_base` at version 5. **Popups are still refused** with a protocol error
(`xdg_surface.get_popup`): an application that opens a menu as an `xdg_popup`
is disconnected until popups are implemented.

## Not done

- The work area is the whole display. Panel and shell bars are not yet
  subtracted; that needs the shell to report its reserved areas.
- `wl_surface.set_buffer_scale` is not implemented yet, so a HiDPI client's
  buffer size is taken as logical pixels.
- Remembering the last position and size of each application across runs.
- The client is not sent a configure with the placed size.
- The placed geometry is kept inside one display only; windows are not
  restored when displays change.

## Tests

`aurea-compositor/tests/placement/` (27) and, with a real Wayland client,
`aurea-wayland/tests/protocol/toplevel.rs` (5).
