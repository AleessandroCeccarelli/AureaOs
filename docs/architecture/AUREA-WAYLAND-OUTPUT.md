<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- AureaOS — Wayland Services -->
<!-- Copyright (C) 2026 Alessandro Ceccarelli -->

# Wayland outputs: `wl_output` and xdg-output

`aurea-wayland` tells clients about the displays through `wl_output` (v4) and
`zxdg_output_manager_v1` (v3). The crate does not depend on the display
contract: the compositor translates `DisplayDescriptor` + `DisplayPlacement`
into `WaylandOutputDescription` and calls
`WaylandCoreState::publish_outputs(display, list)` with the **complete** list.

## Files (`Aurea-Platform/aurea-wayland/src/output/`)

| File | Responsibility |
|---|---|
| `limits.rs` | Bounds: 16 outputs, 128 bytes of text |
| `transform.rs` | Rotation/flip and axis swap |
| `description.rs` | What is published, and its validation |
| `scale.rs` | Fractional scale to integer, logical rectangle |
| `registry.rs` | Validated set and the diff between two sets |
| `binds.rs` | Client resources per output, for broadcasts |
| `globals.rs` | One `wl_output` global per output, the xdg manager |
| `wl_events.rs` | `wl_output` events, gated by bound version |
| `xdg_events.rs` | `zxdg_output_v1` events |
| `dispatch.rs` | Binds and requests |
| `manager.rs` | Applies a list and broadcasts what changed |

## Behaviour

- A refused list (duplicate id or name, invalid entry, too many) changes nothing.
- New output: a global is created. Removed output: the global is removed.
- Changed output (mode, scale, position, rotation): bound clients receive
  geometry, mode, scale, description and `done`; xdg-output clients receive the
  new logical position and size.
- `wl_output.scale` is the integer ceiling of the real scale (150% → 2).
  Logical size is the rotated mode size divided by the exact scale.

## Not done

- `wp_fractional_scale_v1` and `wl_surface.enter/leave` (need surface/output
  tracking), so clients only see the integer scale for now.
- `wl_output` / xdg-output logic is tested from `tests/output/` (outside the source tree); the bind and request glue is
  compiled but not yet exercised by a real client.
- Nothing calls `publish_displays` yet: the display service (KMS/`aurea-display`) must hand the compositor its descriptors and layout at start-up and on every change.
- Rotation is always `Normal`: the display contract has no rotation field yet.

## From the display contract to outputs (compositor side)

`Aurea-Platform/aurea-compositor/src/service/wayland_outputs/` translates the
shared display contract:

| File | Responsibility |
|---|---|
| `identity.rs` | `DisplayId` (128 bit) to output id (halves xor-ed) |
| `adapter.rs` | One display + placement to one description |
| `list.rs` | A layout to the list of outputs |

`WaylandCompositorService::publish_displays(displays, layout)` builds the list
and publishes it. Only connected displays that are enabled in the layout and
have a current mode are published; the scale is the layout's exact value
(numerator/120). Maker and model are `Unknown` until the EDID identity is
carried by the descriptor. Tests: `aurea-compositor/tests/outputs/`.
