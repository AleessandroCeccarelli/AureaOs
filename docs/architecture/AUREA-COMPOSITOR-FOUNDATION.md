<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Compositor Foundation and Module Map

**Status:** active source and architecture guide. Renderer-neutral scene
publication and mapped-window/subsurface production are implemented as
foundations. Popup/Shell production, rendering and end-to-end presentation
remain unimplemented.

## Product goal

AureaOS should feel familiar to people arriving from Windows and macOS while
keeping AureaOS ownership, visual language and APIs. The compositor must make
the standard desktop capabilities compose reliably; product UI and policy stay
in Shell and their domain services.

The compatibility target includes:

- windows that can focus, move, resize, minimize, maximize and enter fullscreen;
- predictable window stacking, snapping, tiling and virtual workspaces;
- multiple displays with stable logical geometry, scale and reconnect behavior;
- keyboard, pointer, touch, gesture, pen and accessibility input paths;
- standard clipboard and drag-and-drop between AureaOS and third-party apps;
- shell surfaces, panels, menus, notifications, capture and system overlays;
- reliable startup, hotplug, session pause/resume, recovery and shutdown.

These are desktop outcomes, not a list of policies for `aurea-compositor` to
absorb. Windowing owns window/workspace policy; Display and KMS own outputs and
presentation; Input and Session own their device lifecycles; Shell owns the
desktop surfaces and interaction policy; Wayland owns protocol resources.

## API sharing rule

Share a capability through the contract that matches its consumer:

| Consumer | Contract boundary |
|---|---|
| Wayland applications, including third-party clients | Standard Wayland protocols for surfaces, input, clipboard, drag-and-drop and shell roles wherever a standard covers the behavior. |
| AureaOS apps and third-party app developers | Stable, toolkit-neutral semantic contracts in `aurea-desktop-api`, with client adapters for the chosen transport. |
| AureaOS platform services | Narrow typed service APIs in the owning domain crate; adapters translate between service contracts and platform protocols. |
| Renderer and compositor internals | Renderer-neutral scene and frame contracts, with Wayland and GPU resource ownership kept in their respective owners. |

`aurea-desktop-api` is the canonical shared application contract, but its
README correctly labels the workspace API as evolving and not yet a released
third-party SDK. Do not promise external stability until versioning,
compatibility rules, authorization and developer documentation are ready.

The current scene types contain `WaylandSurfaceId`, so they are a
compositor-to-renderer contract, not an app-facing API. Keep them in the
compositor boundary for now. If the renderer is extracted into another crate,
first introduce a narrow renderer-facing scene contract with opaque AureaOS
surface identities; do not export protocol resource IDs through
`aurea-desktop-api`. App-visible compositor features should use standard
Wayland or a domain API such as `windows`, `tiling`, `display` or
`drag_drop`, with a service adapter that enforces identity and policy.

## Current source foundation

`Aurea-Platform/aurea-compositor/src/scene/` now contains:

| File | One responsibility |
|---|---|
| `bounds.rs` | Validate logical scene rectangles. |
| `layer.rs` | Define product-level scene stacking groups. |
| `opacity.rs` | Represent bounded opacity without floats. |
| `node.rs` | Describe one committed surface placement. |
| `builder.rs` | Bound scene size, reject duplicate surfaces and order nodes. |
| `frame.rs` | Hold an immutable scene snapshot. |
| `manager.rs` | Publish generations and retain the current snapshot. |
| `error.rs` | Define scene publication failures. |
| `mod.rs` | Keep the scene API narrow. |

`WaylandCompositorService` exposes scene publication and read-only access to
the current snapshot. `service/scene_bridge` currently publishes mapped
toplevel roots using their Windowing geometry and exact committed Wayland
generation, then adds active subsurface descendants in committed bottom-to-top
order. Popup traversal and Shell roles are not yet added. Wayland snapshots
carry committed buffer scale and transform; subsurface logical bounds derive
from transformed, scale-divisible `wl_shm` dimensions. Scene nodes identify
the committed Wayland generation, offset, scale and transform; they do not hold
the buffer or claim that a renderer lease exists. `service/renderer_input`
captures one node at a time, verifies its exact commit generation, and returns
the immutable content with a renderer-use lease. A leased `wl_shm` buffer can
be copied through `copy_shm_pixels()` into owned pixel storage. Completion
returns the single-use lease through the Wayland owner thread after reads end.
This is not a drawing path; GPU import, DMA-BUF and EGL/GLES remain
unimplemented. The separate `renderer/` module now has an initial bounded CPU
compositor for owned SHM pixel snapshots. `render_software_scene()` refreshes
the mapped-window scene, acquires and completes each SHM read lease, then
produces an in-memory BGRA frame. It is not wired to a physical output.
The service also exposes exact `wl_surface.frame` submissions and cancellation
tokens to a future scheduler. A callback can be completed only by returning
the corresponding submission after its actual presentation; render submission
alone is insufficient.

## Ownership and module map

```text
Aurea-Platform/aurea-compositor/src/
  event_loop.rs                 owner-thread event loop
  wayland.rs                    Wayland readiness adapter
  scene/                        neutral composition meaning and snapshots
  renderer/                     CPU reference scene composition
  service/
    runtime.rs                  root assembly and lifecycle coordination
    source_registry/            bounded Calloop source ownership
    wayland_identity/           peer identity bridge
    wayland_outputs/            Display-to-Wayland output translation
    window_bridge/              protocol lifecycle to Windowing translation
    input_bridge/               Input events to Wayland seat translation
    scene_bridge/               mapped window snapshots to scene nodes
    clipboard_bridge/           Clipboard domain adapter
    drag_overlay/               leased drag icon snapshot adapter
    renderer_input/             exact scene commit and renderer lease adapter
```

`components/aurea-desktop/src/composition/resource_policy.rs` supplies explicit
BufferUse counts to the desktop worker.

Future modules are added only when they have real contracts and consumers:

| Module boundary | Owner and responsibility |
|---|---|
| `scene/production/` | Extend the service bridge with popup and Shell role inputs and dedicated ordering rules. It owns no policy. |
| `frame/` | Decide when scene changes request a frame and track frame generations/deadlines. It owns no output submission. |
| `renderer/` or a focused renderer crate | Own EGL/GLES contexts, imported images, render targets and GPU completion. Keep GPU types out of scene and shared APIs. |
| `presentation/` | Translate completed renderer output to Display/KMS contracts. It owns no framebuffer retirement policy. |
| `service/shell_bridge/` | Translate shell surface lifecycle and role metadata into scene inputs. Shell keeps desktop policy and UI. |

Do not create empty folders or generic plugin/event frameworks. Add a module
when its owner, input, output and resource lifetime can be stated concretely.
Keep managers domain-scoped: `SceneManager` owns scene publication only; a
future `FrameScheduler` owns frame requests only; a renderer manager owns only
renderer resources. `WaylandCompositorService` assembles these owners without
turning into a universal manager.

## Buffer and presentation rules

1. Wayland owns surface commits and client release semantics.
2. Scene snapshots name surface identity and commit generation only.
3. A renderer resolves the exact live commit and acquires its own consumer
   lease before reading buffer storage.
4. Renderer completion is explicit and joined with any other consumer lease.
5. Display owns output topology and concrete framebuffer resources; KMS owns
   submission completion and retirement signals.
6. A scene generation, renderer completion or frame callback alone never proves
   that a client buffer is safe to release.
7. Direct scanout remains a later optimization after copy rendering and all
   lifetimes are proven coherent.

The detailed contracts are in [Native Scene and Display Presentation](AUREA-NATIVE-SCENE-AND-DISPLAY-PRESENTATION.md),
[Wayland Surface Lifecycle and Buffer Ownership](AUREA-WAYLAND-SURFACE-LIFECYCLE-AND-BUFFER-OWNERSHIP.md)
and [Wayland Surface to KMS Handoff](AUREA-WAYLAND-SURFACE-TO-KMS-HANDOFF.md).

## Implementation sequence

1. Keep the scene model renderer-neutral and document its invariants.
2. Add popup and Shell role inputs with their own committed ordering rules.
3. Add frame request and scheduling contracts tied to scene changes and output
   presentation deadlines, consuming the service's exact frame submission and
   cancellation tokens.
4. Implement one focused EGL/GLES renderer path with explicit context and
   resource ownership, consuming `RendererSurfaceFrame` and completing it only
   after GPU reads finish.
5. Connect renderer output to Display/KMS and complete exact resource leases.
6. Add Shell roles and overlays, including drag visuals, through their narrow
   bridges.
7. Validate familiar desktop workflows on real clients and displays before
   claiming Windows/macOS-level continuity.

The repository is still in architecture and integration work. Source presence
does not claim a running desktop, visual parity, build success or hardware
verification. See [AureaOS Roadmap](../../ROADMAP.md).

## Test placement

Keep production source free of test modules. Place compositor tests under the
crate's `tests/` tree, organized by responsibility (`scene/`, `frame/`,
`renderer/`, `presentation/`). A production module may expose a small testable
contract, but test fixtures, assertions and harnesses stay outside `src/`.
