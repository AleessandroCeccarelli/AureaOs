# AureaOS — Graphics and Interaction Test Plan

SPDX-License-Identifier: GPL-3.0-or-later

## Purpose

This plan defines the automated, integration and real-hardware coverage required before declaring the desktop effects and window interactions stable. It covers the visible experience and the compositor resources that produce it. A passing unit suite is not evidence that a GPU effect works on a physical output.

## Coverage layers

1. **Deterministic unit tests** — clocks, easing, geometry, material bounds, state transitions and resource-budget arithmetic. No GPU or physical display required.
2. **Compositor integration tests** — a controlled Wayland scene with test clients, synthetic pointer/keyboard input, frame-clock control and a renderer test backend where available.
3. **Hardware validation** — the real GLES2/EGL + DRM/KMS + GBM path on supported GPUs, including the Lenovo reference machine and at least one additional GPU family before broad hardware claims.
4. **Soak and stress runs** — repeated interaction and long-running rendering with resource and frame-time telemetry.

## Dock and Launcher

- Reveal from the bottom edge, retract, remain visible, auto-hide and intelligent mode around fullscreen windows.
- Pointer enters/leaves the activation region repeatedly; include diagonal movement, edge grazing, pointer pauses and rapid direction changes.
- Reverse an animation at its beginning, midpoint and final frame. The sampled position and opacity must not jump at the reversal.
- Verify stacking: Dock above ordinary windows, below the pointer and correct behavior with fullscreen surfaces and popups.
- Verify hit testing for the Dock plate, launcher mark, pinned icons and empty transparent regions.
- Verify pinned app activation, including launching Aurea Terminal, and restore of minimized windows from Dock entries.
- Run 25,000+ reveal/retract reversals in deterministic stress tests and a 30-minute hardware pointer-edge soak.
- Reduced-motion mode must make transitions immediate, without residual animation scheduling or partially visible surfaces.

## Blur, Acrylic, Mica and transparency

- Validate each material preset and custom parameter clamping, including NaN, infinities, negative values and extreme values.
- Verify the sampled backdrop is the content behind the surface, not the surface itself; ensure correct clipping, output scaling, UV orientation and alpha composition.
- Verify horizontal and vertical blur passes, saturation and tint independently, then verify the complete material composition.
- Exercise overlapping translucent surfaces, rounded corners, shadows, popups, Dock, Launcher and Quick Settings.
- Confirm damage updates refresh the backdrop and that moving a window behind a stationary translucent surface does not leave stale pixels.
- Verify reduced-transparency mode bypasses expensive backdrop sampling and uses the accessible opaque treatment.
- Stress repeated capture/clear, output disable/enable, renderer teardown and recreation. No stale GPU handles, unbounded texture growth, CPU readback or use-after-retirement.
- Run at native resolution and scaled output modes; include 1280x720, 1920x1080 and 4K where hardware permits.

## Window lifecycle and motion

- Open, focus, unfocus, move, resize, snap, tile, maximize, restore, minimize to Dock, restore from Dock and close.
- Verify close requests follow the XDG toplevel close protocol; a client that delays or ignores close must not be force-freed by the compositor.
- Verify minimize hides the surface without destroying it; restore returns it to the correct workspace, stacking and focus state.
- Verify maximize uses the output work area and restore returns to the exact saved position and size.
- Verify fullscreen entry/exit, including Dock intelligent/always-visible/auto-hide policy and restoration of the previous window geometry.
- Interrupt every supported entrance/exit transition with the opposite action. No geometry discontinuity, stuck opacity, ghost surface or stale animation timer.
- Verify reduced-motion policy for all window transitions, not only Dock and Launcher.
- Exercise multiple workspaces, tab groups, snap groups, popups and dead-client cleanup while transitions are active.

## Window animation matrix

Each lifecycle transition must be checked at:
- initial frame, midpoint and completed frame;
- 60 Hz and high-refresh outputs where available;
- normal and reduced-motion policy;
- light and dark appearance;
- fractional and integer output scale;
- interrupted and rapidly repeated input.

The compositor must keep geometry finite and inside the valid output/work-area bounds. A completed transition must land exactly on its target state.

## Stress profiles

| Profile | Workload | Required observations |
|---|---|---|
| Interaction burst | 25,000 Dock/Launcher reversals and repeated window state changes | No jumps, invalid state, panic or stuck transition |
| Window storm | Repeatedly create, map, move, resize, minimize, restore and close many test clients | Correct lifecycle, focus and stacking; no orphan surfaces |
| Effects churn | Repeatedly enable/disable backdrop capture and switch material presets | Bounded GPU allocations; resources released on teardown |
| Damage storm | Continuously move/resize windows behind translucent surfaces | No stale backdrop, excessive full-output redraw or runaway frame queue |
| Multi-output | Attach/detach outputs, change mode/scale and move windows between outputs | Output-local resources recreated and released correctly |
| Long soak | At least 30 minutes of animated desktop use with periodic window churn | Stable memory/VRAM trend, no increasing latency or rendering degradation |
| Recovery | Simulate renderer/output loss where the backend permits, then reinitialize | Clean recovery or controlled fallback; no stale EGL/GBM/DRM resources |

## Manager refactor regression and stress coverage

The manager source layout is intentionally split into focused implementation modules while retaining one authoritative state owner and the existing facade methods. The following deterministic suites protect those boundaries:

- Pointer manager tests in `input/pointing/manager/tests.rs` cover inventory, preference isolation, reclassification and device-class coexistence. Mouse-button state tests are owned by `aurea-input/src/mouse_buttons.rs`; compositor-only button aggregation stress tests were removed after the service extraction.
- Desktop manager unit tests live in `desktop/manager/tests.rs`; stress scenarios live in `desktop/manager/stress.rs`. They cover independent wallpaper state, invalid workspace selection, 20,000 workspace/snapshot switches and 10,000 theme/background updates.
- Window-manager state and tab-group implementation files are nested below `window_manager/state/` and `window_manager/tab_groups/`; the public `window_manager` facade remains the entry point. Existing behavior tests continue to exercise that facade rather than depending on private implementation paths.
- Render-scene tests are declared by `render/scene/mod.rs` and resolve to `render/scene/tests.rs`. Surface composition remains a facade whose implementation is split below `render/surface_composition/`.

These are source-level test scenarios, not a report of execution. Run the compositor suite on Fedora after the structural pass is complete; physical DRM/GLES and soak validation still require the real hardware path.

## Performance and quality telemetry

Capture frame duration, missed presentation deadlines, animation completion latency, CPU time, GPU time when available, backdrop texture dimensions and allocation bytes, cache size, output mode/scale, renderer reset count and memory/VRAM trend.

Use the active output refresh interval as the frame budget. Report median, p95 and p99 frame times and missed-frame percentage; do not hide outliers behind an average. Performance gates should be calibrated on the reference hardware and recorded per GPU/output profile rather than assuming every GPU has identical capacity.

## Release gate

- Unit and deterministic stress tests pass.
- Compositor integration tests cover all lifecycle transitions and their interrupted variants.
- Hardware checks confirm the real GLES/DRM path; a mock renderer alone is insufficient.
- No reproducible visual corruption, stale backdrop, focus/stacking regression, resource leak or crash.
- Performance results and hardware profile are attached to the validation record.
- Any unsupported GPU/effect combination degrades gracefully to a non-blurred translucent or opaque surface.

## Current implementation boundary

The repository already has Dock geometry and motion tests, Launcher transition tests, window-manager lifecycle operations and the initial backdrop material/shader infrastructure. The new deterministic stress coverage extends Dock motion and backdrop material validation. Full GPU-pass verification, automated window-client lifecycle scenarios and physical-GPU soak tests remain separate implementation/validation work and must not be marked as passing until actually executed.
