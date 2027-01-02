<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- AureaOS — App Window -->
<!-- Copyright (C) 2026 Alessandro Ceccarelli -->

# App Window — the one window model for every application

- Status (31 December 2026): model and Wayland back end written and tested in a development sandbox. The back end ran one real window against `weston` (headless): configure, paint, tick, close. Keyboard, pointer, HiDPI and cursor-shape paths compile but have **not** been exercised by real input, and nothing is verified on an AureaOS session or on hardware. Aurea Terminal does not use it yet.
- Decision (31 December 2026): AureaOS applications, first-party and third-party, are written against one window model and never against Wayland. This follows the principle that system APIs are shared with every application.

## Why

Aurea Terminal opens its window with about 2,500 lines of its own Wayland code (`aurea-terminal-wayland/src/host`). Every other application would have had to copy them. The generic part now lives in two shared crates; the Terminal copy stays untouched until the Terminal moves over (see Migration).

## Crates

| Crate | Responsibility | Dependencies |
|---|---|---|
| `Aurea-APIs/aurea-app-window` | The model: `App` trait, `Event`, `Request`/`Context`, `Frame`, `WindowConfig`, `WindowState`, `Cursor`, keys, pointer, plus the pure logic every back end needs (scale choice, scroll grouping, click counting, key-repeat timing, resize-edge hit test). No window, no drawing, no I/O. 20 tests. | `xkeysym` only |
| `Aurea-APIs/aurea-app-window-wayland` | `run(app)`: xdg-shell window, `wl_shm` frames recycled on release, seat with keyboard (xkbcommon, client-side auto-repeat) and pointer (scroll grouped per frame), `wp_fractional_scale_v1` + `wp_viewporter`, `wp_cursor_shape_v1`, server-side decoration negotiation. 1 integration test against `weston --backend=headless` (skipped when `weston` is missing). | `wayland-client`, `wayland-protocols`, `calloop`, `xkbcommon` |

## The model

An application implements `App`:

- `config()` — app id, title, size, minimum size, tick interval.
- `event(event, context)` — `Resized { width, height, scale, state }` (always first, and again when size, state or scale change), `Focus`, `Key`, `Modifiers`, `Pointer`, `Scroll`, `DropHover(bool)` (a drag carrying files is over the window or gone) and `FilesDropped(paths)`.
- `tick(context)` — periodic work, for picking up the result of a worker.
- `needs_paint()` / `paint(info) -> Frame` — the application draws a finished picture of `width × scale` by `height × scale` device pixels (premultiplied ARGB). A picture of the wrong size is refused and logged, never stretched.
- `close_requested(context)` — defaults to closing; an application with unsaved work asks first.

The application answers through a `Context`: `close`, `minimize`, `toggle_maximize`, `set_fullscreen`, `begin_move`, `begin_resize`, `set_title`, `set_cursor`, `redraw`. Because nothing in the model touches a display, an application is tested by calling `event` and `paint` directly, and moving to another back end changes no application code.

`WindowState` tells the application who draws the window frame. When the compositor does not decorate (no server-side decoration), `draws_own_frame()` is true and the application draws caption buttons and a resize border (`edge_at` finds the edge; `begin_resize` starts the resize). The shared look of that frame belongs to Human Interfaces, not to this crate.

## Scale

A fractional scale is rounded up to the next whole number and the viewport maps the buffer back to the logical size, so the compositor only ever scales down and text stays sharp. Without the protocols the integer scale of the surface or of the outputs it touches is used.

## Limits and open points

- Drag and drop is in for **receiving files only**: the Wayland host binds `wl_data_device_manager` through `aurea-wayland-drag-drop`, accepts a drag only when it offers `text/uri-list`, reads the list on a worker (bounded by the file-list limits of `aurea-desktop-api`), and delivers the local paths as `FilesDropped`. Text, images and remote addresses are not accepted; dragging *out* of a window and dropping other kinds of data are not in the model. Tested only up to the protocol objects binding under a headless compositor; a real drag has not been tried.
- Not in the model yet: clipboard, drag and drop of anything but files, activation tokens, input method / text input, touch and tablet input, popups and menus as separate surfaces, subsurfaces, multiple windows per process, window icons, progress hints. Clipboard and drag and drop reuse `aurea-wayland-clipboard` and `aurea-wayland-drag-drop`, so they come next.
- Frame pacing is one frame in flight; there is no presentation-time feedback.
- No GPU path: frames are CPU pixels in shared memory, like the Terminal's.
- No accessibility tree yet (see the text and accessibility document).

## Migration

1. Conspectus is the first user.
2. When the model has clipboard, drag and drop and activation, Aurea Terminal moves over and its private `host/` and the window parts of `chrome/` are deleted. This is a change to Terminal code and is done only with the owner's agreement.
3. Third-party applications use the same two crates; the model does not expose first-party-only calls.
