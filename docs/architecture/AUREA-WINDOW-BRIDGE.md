<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- AureaOS — Native compositor -->
<!-- Copyright (C) 2026 Alessandro Ceccarelli -->

# Window bridge: Wayland surfaces to windows

`aurea-wayland` knows surfaces; `aurea-windowing` knows windows, focus and
workspaces. Neither depends on the other. The compositor keeps the one mapping
between them in `Aurea-Platform/aurea-compositor/src/service/window_bridge/`.

## Flow

1. `xdg_shell` pushes `XdgToplevelEvent`s into a bounded queue (1024, oldest
   dropped): `Created` (role assigned), `Mapped` (first buffer after the
   initial configure), `Unmapped` (null buffer), `Destroyed` (object gone,
   including client disconnect).
2. Every loop turn `WaylandCompositorService` calls `WindowBridge::process`,
   which drains those events, then the `ActivationRequest`s of xdg_activation.
3. The bridge registers, maps, unmaps and removes windows in `WindowingService`
   and turns an activation request into `request_activation(window, trusted)`.

| File | Responsibility |
|---|---|
| `surface_map.rs` | surface to window, both directions |
| `initial_geometry.rs` | placeholder start rectangle (800x600 at 0,0), kept until the window is placed |
| `placement/`, `place.rs` | where a window appears when it becomes visible (see AUREA-WINDOW-PLACEMENT.md) |
| `bridge.rs` | policy calls per event; generic over the surface key, so it is testable without a client |
| `process.rs` | draining `WaylandCoreState` into the bridge |

## Rules

- At most 4096 bridged windows. A toplevel past the limit keeps working as a
  surface but is not a managed window.
- Events for unknown surfaces are ignored (a toplevel can be destroyed after a
  refused creation).
- Created windows are not visible and have no focus until `Mapped`; the first
  mapped window takes focus.
- The shell reads the result with `WaylandCompositorService::windowing()`.

## Not done

- The configure round trip with the client (size, states) is not driven by
  the policy yet: the window record gets its placed geometry, the client is
  not told.
- Title and app id are not forwarded to the window record (needed by the dock
  and the task switcher).
- The bridge logic is tested with plain keys in
  `aurea-compositor/tests/window_bridge/`; what a real client reports when its
  window becomes visible is tested in `aurea-wayland/tests/protocol/toplevel.rs`.
