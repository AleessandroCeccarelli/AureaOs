<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS XDG Shell Protocol Inventory

**Status:** source-backed protocol inventory for the pinned `wayland-protocols = 0.32.13` dependency. This document inventories the stable XML surface; it is not an implementation claim.

## 1. Authoritative source and version

The dependency used by `Aurea-Platform/aurea-wayland` is exactly `wayland-protocols = 0.32.13`. Its packaged source contains:

`protocols/stable/xdg-shell/xdg-shell.xml`

The XML declares five interfaces, all at protocol version 7:

- `xdg_wm_base`
- `xdg_positioner`
- `xdg_surface`
- `xdg_toplevel`
- `xdg_popup`

This inventory is tied to that exact dependency version. Any dependency update requires re-running the inventory against the new packaged XML before changing advertised protocol versions or implementation assumptions.

## 2. Interface inventory

### 2.1 `xdg_wm_base` — version 7

**Requests**
- `destroy` — destructor; illegal while child surfaces created through this instance remain alive (`defunct_surfaces`).
- `create_positioner` — creates an `xdg_positioner`.
- `get_xdg_surface` — associates an `xdg_surface` with a `wl_surface`; the underlying surface must not already have an incompatible role.
- `pong(serial)` — acknowledges a compositor ping.

**Events**
- `ping(serial)` — client liveness challenge.

**Errors**
- `role = 0`
- `defunct_surfaces = 1`
- `not_the_topmost_popup = 2`
- `invalid_popup_parent = 3`
- `invalid_surface_state = 4`
- `invalid_positioner = 5`
- `unresponsive = 6`

### 2.2 `xdg_positioner` — version 7

**Requests**
- `destroy` — destructor.
- `set_size(width, height)`
- `set_anchor_rect(x, y, width, height)`
- `set_anchor(anchor)`
- `set_gravity(gravity)`
- `set_constraint_adjustment(mask)`
- `set_offset(x, y)`
- `set_reactive()` — since version 3.
- `set_parent_size(width, height)` — since version 3.
- `set_parent_configure(serial)` — since version 3.

**Validation**
- A complete positioner requires a nonzero size and a nonzero anchor rectangle.
- Size dimensions must be positive.
- Anchor rectangle dimensions cannot be negative; the rectangle must satisfy the parent window-geometry constraints when used.
- Anchor and gravity values must be valid enum values.
- Constraint adjustment is a bitfield; the protocol defines the precedence flip, slide, resize.
- The compositor snapshots the positioner rules when a popup/reposition request consumes them. Later edits or destruction of the positioner do not mutate a previously consumed snapshot.

**Error**
- `invalid_input = 0`

### 2.3 `xdg_surface` — version 7

**Requests**
- `destroy` — destructor; the role object must be destroyed first.
- `get_toplevel` — assigns the toplevel role.
- `get_popup` — assigns the popup role using an optional parent `xdg_surface` and an `xdg_positioner`.
- `set_window_geometry(x, y, width, height)` — double-buffered window geometry.
- `ack_configure(serial)` — acknowledges a configure sequence.

**Events**
- `configure(serial)` — terminates a configure sequence and makes the accumulated role configure state coherent.

**Errors**
- `not_constructed = 1`
- `already_constructed = 2`
- `unconfigured_buffer = 3`
- `invalid_serial = 4`
- `invalid_size = 5`
- `defunct_role_object = 6`

**Critical lifecycle semantics**
- Creating `xdg_surface` does not itself assign a role. A role-specific object must be created before any other `xdg_surface` request.
- A `wl_surface` already carrying a buffer cannot be converted into an `xdg_surface`; attaching/manipulating a buffer before the first configure is a protocol error.
- The client creates and configures the role, then performs an initial commit without a buffer.
- The compositor sends initial surface state and `xdg_surface.configure`; the client acknowledges a valid serial before committing the buffer that maps the surface.
- Mapping requires a role, committed XDG and role-dependent state, and a committed buffer.
- After unmapping, the role remains assigned, but the client must perform the initial no-buffer commit/configure/acknowledge sequence again before attaching a buffer.
- Configure serials are per-`xdg_surface`. An acknowledgement consumes the referenced serial and earlier outstanding configure serials for that surface. Re-acknowledging a consumed serial or acknowledging an older serial than the last acknowledged one is invalid.
- Multiple acknowledgements may occur before the next surface commit; only the last acknowledgement before that commit identifies the configure being answered.
- Window geometry is double-buffered and represents visible bounds, not necessarily the full buffer extents.

### 2.4 `xdg_toplevel` — version 7

**Requests**
- `destroy` — destructor; destroys the role and unmaps the surface.
- `set_parent(parent)`
- `set_title(title)`
- `set_app_id(app_id)`
- `show_window_menu(seat, serial, x, y)`
- `move(seat, serial)`
- `resize(seat, serial, edges)`
- `set_max_size(width, height)`
- `set_min_size(width, height)`
- `set_maximized()`
- `unset_maximized()`
- `set_fullscreen(output)`
- `unset_fullscreen()`
- `set_minimized()`

**Events**
- `configure(width, height, states)`
- `close()`
- `configure_bounds(width, height)` — since version 4.
- `wm_capabilities(capabilities)` — since version 5.

**Versioned state values**
- Base states: maximized, fullscreen, resizing, activated.
- Since version 2: tiled_left, tiled_right, tiled_top, tiled_bottom.
- Since version 6: suspended.
- Since version 7: constrained_left, constrained_right, constrained_top, constrained_bottom.

**Errors**
- `invalid_resize_edge = 0`
- `invalid_parent = 1`
- `invalid_size = 2`

**Critical lifecycle and policy semantics**
- A null buffer commit unmaps the toplevel. Unmapping cancels active interactive operations and resets toplevel attributes to the post-`get_toplevel` state.
- Remapping requires a new initial no-buffer commit and configure handshake.
- Parent relationships must not form cycles; a parent must be distinct from the child and cannot be one of its descendants.
- Interactive move, resize and window-menu requests require a valid recent user-input serial. The compositor must validate seat ownership and serial provenance; the XDG request itself is not proof of user intent.
- Resize edge values must be validated against the protocol enum.
- Min/max sizes are double-buffered and must be mutually consistent.
- Maximize/fullscreen requests are requests to compositor policy, not direct client authority over geometry or output selection.
- `set_minimized` is a one-way request; the protocol does not provide an unminimize request or a direct minimized-state query.
- For version 5+, `wm_capabilities` must be sent before the first `xdg_surface.configure`, and again before a configure when capabilities change. Advertise only implemented operations.
- Version 7 constrained-edge states are relevant to tiled/edge-constrained resize behavior; they must not be emitted unless AureaOS can accurately describe the current constraint.

### 2.5 `xdg_popup` — version 7

**Requests**
- `destroy` — destructor; dismisses and unmaps the popup. Only the topmost popup may be destroyed in a nested popup chain.
- `grab(seat, serial)`
- `reposition(positioner, token)` — since version 3.

**Events**
- `configure(x, y, width, height)`
- `popup_done()`
- `repositioned(token)` — since version 3.

**Errors**
- `invalid_grab = 0`

**Critical lifecycle semantics**
- A popup parent must be mapped before the popup itself.
- Popup configure is followed by `xdg_surface.configure`; the new geometry becomes effective only after the client acknowledges the matching configure.
- Nested popup/grab stacks obey strict topmost-first dismissal/destruction ordering.
- A grab must be backed by a valid user action serial and a supported seat path. The parent must be a toplevel or an explicitly grabbed popup for nested grabs.
- `reposition` consumes a snapshot of the supplied positioner. The opaque token is returned by `repositioned`; the resulting popup configure and `xdg_surface.configure` must be acknowledged before the new position takes effect.
- A popup dismissal sends `popup_done` and unmaps the popup. The role and protocol-resource destruction remain separate lifecycle observations.

## 3. Version feature gates

| Version | XDG Shell additions relevant to AureaOS |
|---|---|
| 1 | Core toplevel, popup, positioner, configure and lifecycle protocol |
| 2 | Tiled-edge toplevel state values |
| 3 | Reactive positioners, parent-size/configure hints, popup reposition/repositioned |
| 4 | Toplevel configure bounds |
| 5 | Toplevel window-manager capabilities |
| 6 | Toplevel suspended state |
| 7 | Toplevel constrained-edge state values |

The XML declares interface version 7 for all five interfaces. AureaOS may bind and advertise a lower version while implementing an incremental subset, but it must not advertise version 7 until all version 7 requests, events, enums and lifecycle semantics on every globally reachable interface are implemented correctly. In particular, publishing `xdg_wm_base` makes the associated positioner, surface and role object factories reachable; an incomplete popup or positioner path cannot be hidden behind a toplevel-only claim.

## 4. Architectural consequences for AureaOS

1. XDG Shell is not a single toplevel handler. It is a protocol family with shared role, configure and resource-lifecycle state.
2. Positioner is a value-object protocol with validation and snapshot semantics; it must not own popup placement policy.
3. Windowing owns policy decisions (placement, workspaces, stacking, focus and state transitions). XDG translates protocol requests/events to and from that policy through the compositor adapter.
4. Input owns trusted input serial provenance. XDG must not treat a client-supplied serial as self-authenticating.
5. Display owns output identity. Fullscreen output requests are preferences resolved through the compositor/Windowing/Display boundary, never stored as raw output ownership in XDG policy.
6. Popup stacking/grab state is a protocol interaction stack, not a second general window stack.
7. Surface buffer lifetime and renderer/KMS completion remain governed by the separate Wayland surface and KMS handoff contracts.

## 5. Implementation order derived from the inventory

1. Define server-assigned client identity and stable surface identity/role slot.
2. Define XDG protocol value types: role state, positioner snapshot, configure snapshot/serial queue, toplevel metadata, popup stack state and typed errors.
3. Implement `xdg_positioner` validation and immutable snapshot behavior.
4. Implement `xdg_surface` role assignment, construction state and configure serial discipline.
5. Implement `xdg_toplevel` state/metadata requests and configure event sequencing.
6. Implement popup lifecycle and topmost stack rules, including grabs and repositioning.
7. Implement `xdg_wm_base` client liveness and child-resource accounting; publish the global only when all required baseline paths are complete.
8. Add the compositor-owned Windowing/Wayland adapter.
9. Only after the architecture and implementation slices are complete, schedule the agreed validation phase.

No build, tests, CI, ISO creation or hardware verification is authorized during this architecture phase.

## 6. Source

- Exact packaged XML: [rust-wayland-protocols 0.32.13 — stable/xdg-shell/xdg-shell.xml](https://sources.debian.org/src/rust-wayland-protocols/0.32.13-1/protocols/stable/xdg-shell/xdg-shell.xml)
- Crate module that includes the XML: [rust-wayland-protocols 0.32.13 — src/xdg.rs](https://sources.debian.org/src/rust-wayland-protocols/0.32.13-1/src/xdg.rs)
- AureaOS dependency declaration: `Aurea-Platform/aurea-wayland/Cargo.toml`
- Related implementation contract: [Aurea Wayland XDG Shell Lifecycle](AUREA-WAYLAND-XDG-SHELL-LIFECYCLE.md)
