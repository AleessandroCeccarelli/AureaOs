# Friday First-Desktop ISO Acceptance Test

Target: Friday 4 December 2026  
Scope: boot the AureaOS Fedora Live ISO on the Lenovo to one graphical output showing the embedded default wallpaper and a visible, moving physical mouse pointer. No synthetic client window is part of this milestone. Dock, launcher, menus, settings and additional shell UI remain outside this narrow acceptance target.

## What the source currently implements

- The Wayland seat pointer is initialized during server construction.
- The compositor starts with Smithay's default named cursor status.
- The built-in 32×32 high-contrast arrow is rasterized as RGBA and uploaded once to the OpenGL ES texture cache.
- Every render scene combines the current seat pointer location with the cursor image status.
- The OpenGL ES surface compositor computes output-relative cursor geometry and draws the native arrow after desktop surfaces and the desktop context menu.
- Relative libinput motion from registered mouse/touchpad devices updates the Wayland seat pointer, constrains it to enabled output geometry, and requests output frames.
- Startup centers the pointer on the first enabled output and requests a frame.
- The startup path now fails clearly if active outputs exist but the pointer cannot be placed on the primary output.

These are source-level findings. They do not prove the native Fedora hardware path has succeeded; only a boot and physical mouse test can establish that.

## First-frame wallpaper acceptance

The official default `aureaos-blue-flow.jpg` (3840×2160 JPEG) is embedded in the compositor binary. The first output frame starts bounded worker decoding. The event loop polls decode completion and requests a fresh output frame when the selected wallpaper becomes ready; the renderer then imports the RGBA8 pixels into its renderer-local GLES texture cache before composing the wallpaper element. This upload currently occurs on the renderer thread and is not a separate asynchronous fence-backed wallpaper upload job.

The native cursor's built-in arrow is uploaded immediately when the first named-cursor scene is rendered. The selected Xcursor theme asset is read and decoded by a bounded worker, then uploaded by the renderer thread; the built-in arrow remains visible while that work is pending or unavailable. The native compositor is the desktop: no demo client, Welcome window or environment flag is involved in selecting the visible desktop.

On the physical boot:

1. Confirm the default wallpaper appears without moving the mouse or opening a window.
2. Confirm it fills the active output without stretching or leaving unintended margins.
3. Confirm the pointer is visible over the wallpaper on the first desktop frame.

If the wallpaper does not appear, inspect the bounded decode worker, renderer-thread `TextureBuffer::from_memory` import,
and the `Wallpaper texture cache` diagnostics before changing image assets.

## Before the native run

On Fedora, from the repository root:

```bash
git switch main
git pull --ff-only origin main
cargo fmt --all -- --check
cargo check -p aurea-compositor --features drm
cargo test -p aurea-compositor --features drm
```

Fix all reported compile, formatting and test failures before proceeding. Do not generate an ISO until the native run is successful.

## Native boot and physical test

Run the existing diagnostic launcher from a normal local user session:

```bash
bash tools/run-aurea-native-test.sh
```

It builds the desktop executable, captures PCI/DRM/input/libinput/EGL/OpenGL ES capability inventory, launches the native DRM/OpenGL ES desktop, and collects the run diagnostics. It expects a valid `XDG_RUNTIME_DIR` and an interactive local session.

Once the graphical output is visible:

1. Confirm the compositor's own desktop scene is visible; no synthetic client window is launched.
2. Confirm the wallpaper fills the active monitor without stretching or unintended margins.
3. Confirm the white arrow with dark outline is visible without moving the mouse.
4. Move the physical mouse slowly in all four directions. The arrow must follow continuously.
5. Move to each edge and corner. It must remain inside the display.
6. Exit with Ctrl+C and allow the diagnostic script to collect the report.

## Acceptance criteria

The Friday ISO milestone is met only when all are true:

- Native desktop reaches a visible frame without a compositor startup/render error.
- The default pointer arrow is visible on that frame before any mouse movement.
- Physical relative mouse motion moves the on-screen arrow.
- Pointer motion remains within enabled output bounds.
- The Live session displays the compositor-owned desktop scene without a synthetic client window.
- The run exits cleanly or the reason for failure is captured in the diagnostic report.
- The actual Fedora Live ISO, not only the host-native diagnostic executable, has been booted on the Lenovo and passed the same wallpaper, pointer-visibility and physical-motion checks.

The installed session launcher now stops with an explicit DRM-device diagnostic if `/dev/dri/card*` does not appear within its bounded 15-second startup window. Its no-device, clean-exit and compositor-failure paths have dedicated shell-level CI coverage.

If the cursor is absent, do not change themes or cursor assets first. Inspect in this order:

1. `AureaOS pointer: startup capability ready` — seat capability and initial placement.
2. `AureaOS input: device added` / `Pointing device connected` — libinput discovery and classification.
3. `AureaOS render: pending output` and `render_output completed` — frame scheduling and presentation.
4. OpenGL ES errors involving native cursor texture upload, descriptor binding, draw submission or KMS presentation.
5. The current cursor status: `Hidden`, `Named` or client-provided `Surface`.

If the arrow is visible but does not move, inspect libinput device discovery, the `PointerMotion` event branch, registration state, output bounds and session-active state.

## Friday delivery sequence

1. Pass the grouped Fedora 45 source checks and native DRM/GLES run.
2. Build the Live ISO locally with the repository's KIWI script and retain its checksum/provenance report.
3. Boot that exact ISO on the Lenovo.
4. Accept the milestone only after the wallpaper is visible at first desktop frame and the physical pointer is visible and moves correctly. If any step fails, keep the ISO as a diagnostic artifact and fix the source/build integration before calling the milestone complete.

## Changes in this readiness pass

- Added tests that the default named cursor becomes a native cursor in a render scene at the seat pointer location; missing pointer locations and explicitly hidden cursor states do not create a native cursor.
- Added OpenGL ES cursor-geometry tests proving the default arrow intersects the active output and is clipped out on a different output.
- Made startup placement failure explicit when active outputs exist, rather than silently leaving the cursor at a potentially invalid default coordinate.
- No build, formatter, test, OpenGL ES run or physical-device validation has been performed in this source-editing pass.
