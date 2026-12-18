<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Smithay GLES2/EGL Capture Target Design

**Status:** Renderer API reconnaissance complete; checked allocation policy, offscreen renderbuffer, bounded target pool, ordered-scene renderer, per-output capture owner, explicit one-shot screenshot operation and synchronous RGBA8 readback implemented; active output-loop/session authorization wiring and recording-grade transfer pending  
**Pinned renderer:** Smithay 0.7.0, `renderer_gl`, `backend_egl`  
**Scope:** Dedicated offscreen rendering and CPU-frame delivery for Aurea Capture

## 1. Decision summary

Use the active Smithay `GlesRenderer` and its offscreen rendering interfaces. Do not introduce another renderer, a second EGL display, a second GBM device, or a readback path that touches the KMS swapchain.

Smithay 0.7.0 documents:
- `Offscreen<GlesRenderbuffer>` and `Offscreen<GlesTexture>` for creating offscreen framebuffer storage;
- `Bind` for binding supported targets;
- `Renderer::render` for rendering into a bound target;
- `ExportMem::copy_framebuffer` and `map_texture` for copying framebuffer contents into a CPU-readable mapping;
- `ExportMem::can_read_texture` and `copy_texture` for texture readback.

These are real APIs in the pinned renderer, not hypothetical custom GL calls. However, the documented `ExportMem` interface is a copy-and-map interface. It does not promise asynchronous completion, PBO-backed staging, or a non-blocking fence-polling contract. Therefore it is suitable as a capability-checked prototype/screenshot path only after measuring its synchronization behavior; it is not approved for the compositor's frame-critical recording path.

## 2. Current AureaOS ownership

The active runtime has one `GlesBackend` per DRM device. It owns the device GBM handle, EGL display and Smithay `GlesRenderer`. Each `SmithayDrmOutput` owns its Smithay `DrmCompositor`, which controls swapchain allocation, framebuffer export and KMS submission.

The active output render path:
1. Builds the immutable AureaOS `RenderScene`.
2. Converts scene content into Smithay GLES render elements.
3. Calls `DrmCompositor::render_frame`.
4. Waits for Smithay's primary-plane render sync when required.
5. Calls `queue_frame` and retains pending ownership until the matching CRTC VBlank.

The capture target must be separate from all buffers allocated or managed by `DrmCompositor`. It must not be obtained by retaining a primary-plane swapchain element, importing the KMS framebuffer back into GLES, or reading a buffer after `queue_frame`.

## 3. Proposed module responsibilities

Keep each responsibility in a small module:

| Module | Responsibility |
|---|---|
| `gles/capture_target.rs` | Own one Smithay offscreen buffer and its dimensions/format |
| `gles/capture_target_pool.rs` | Bound target count and total allocated bytes per output |
| `gles/capture_render.rs` | Draw a prepared ordered scene into a leased offscreen target and wait for render completion |
| `gles/capture_output.rs` | Own one output's bounded target pool and expose explicit render/readback operations |
| `gles/capture_readback.rs` | Export a target to validated, owned, top-to-bottom RGBA8 pixels |
| `gles/capture_readback.rs` | Perform capability-checked pixel export and document sync behavior |
| `capture.rs` | Publish an owned `CaptureFrame` into the session inbox |
| `aurea-capture` | Own session state, bounded CPU queue, worker and output pipeline |

The pool and target types remain inside the compositor crate. `gles/capture_budget.rs` implements checked target geometry and per-output count/byte admission limits. `gles/capture_target.rs` creates one Smithay `GlesRenderbuffer` offscreen target on the existing renderer using `Offscreen::create_buffer` and `Fourcc::Abgr8888` (RGBA8 storage, four bytes per pixel). `gles/capture_target_pool.rs` reuses exact-size targets, admits new allocations against the configured count/byte budget, and retains targets until the pool is dropped. It deliberately does not evict or resize a target implicitly: callers must retire and recreate the pool at a safe lifecycle boundary. `gles/capture_render.rs` now binds a leased renderbuffer, clears it, draws the supplied ordered Smithay render-element list at the requested scale, finishes the frame and waits through `Renderer::wait` on the returned Smithay sync point before returning. It validates that the target and output dimensions match. `gles/capture_output.rs` owns one output-local pool and exposes both separate render/readback operations and `capture_frame`, an explicit one-shot operation that renders then immediately copies an owned `CaptureFrame`. The caller must verify the active session authorization before invoking it and submit the returned frame to that session's bounded inbox. Neither operation is invoked automatically by `SmithayDrmOutput` or the active output loop. `gles/capture_readback.rs` now provides a separate synchronous prototype: it rebinds the offscreen renderbuffer, calls Smithay `ExportMem::copy_framebuffer` in `Abgr8888`/RGBA8, maps the pixel-pack buffer, validates format and exact byte length, normalizes Smithay's vertically flipped mapping to top-to-bottom rows, and returns owned pixels. It rejects byte sizes that exceed the signed arithmetic range used internally by Smithay 0.7.0. `GlesCapturePixels::into_capture_frame` converts the validated buffer into the technology-independent `CaptureFrame`. This mapping can block and is approved only for explicitly requested screenshots/correctness experiments, not continuous recording. No asynchronous lease/reclamation mechanism exists yet. The capture core must not depend on Smithay, GLES, EGL, GBM or DRM.

## 4. Target selection

Start with Smithay's `GlesRenderbuffer` offscreen target, created through `Offscreen::create_buffer` on the existing per-device `GlesRenderer`. This is now implemented by `gles/capture_target.rs`. It is the narrowest documented framebuffer abstraction and avoids designing a custom EGLImage/GBM allocator before proving it is needed.

At target creation:
- use the physical output's pixel dimensions and a supported FourCC;
- reject zero dimensions and checked-multiply width, height and bytes-per-pixel before allocating;
- enforce per-output target-count and byte budgets;
- key the pool by output identity, dimensions, format and renderer/context identity;
- retire old-size targets after outstanding work is complete;
- create targets only while an authorized capture session is active.

The exact supported FourCC set must come from the renderer's offscreen target support, not from the KMS scanout format list. Do not assume that the `Argb8888`/ `Xrgb8888` scanout choices imply the same offscreen export layout.

A `GlesTexture` target remains an alternative if the implementation needs a texture handle for a separate copy/export operation. Select it only after confirming the exact Smithay 0.7 format, alpha and export behavior. Do not keep both target types without a demonstrated requirement.

## 5. Scene composition

The implementation reuses the same immutable `RenderScene` preparation and ordered render-element list as the physical output. It includes the same desktop wallpaper, application surfaces, AureaOS shell artwork, window chrome, overlays and cursor policy. `GlesCaptureOutput::capture_frame` can bind a bounded offscreen target, draw that prepared list, wait for the Smithay render sync point, then perform synchronous readback. The DRM output does not yet own or invoke this helper, so the active presentation loop still produces only the physical KMS frame.

Do not call `SmithayDrmOutput::render_wayland_surfaces` a second time for capture: that method renders through `DrmCompositor` and submits to KMS. Extract only the renderer-neutral preparation step that builds the final ordered `AureaGlesRenderElement` list, then let two explicit targets consume that list:
- Smithay's existing DRM compositor target for presentation;
- the separately leased offscreen capture target for capture.

This extraction must preserve one source of truth for element ordering and must not mutate or duplicate the scene snapshot. It should be a narrow refactor, not a second composition implementation.

The offscreen render must use the exact output dimensions, scale, transform, origin and display-color overlay of the presented scene. If capture cursor inclusion is configurable, construct the render-element list with an explicit cursor policy rather than removing cursor pixels after readback.

## 6. Readback stages

### Stage A — capability and correctness prototype

Use `ExportMem::copy_framebuffer` on the bound offscreen target, then `map_texture` to obtain bytes. This prototype is now implemented in `gles/capture_readback.rs`; it should be used to establish:
- supported FourCC and returned byte layout;
- row stride and buffer length;
- vertical orientation;
- alpha/premultiplication behavior;
- whether the operation waits for GPU completion;
- CPU cost at representative resolutions.

The mapping must be copied into an owned `Vec<u8>` before its Smithay mapping or target is released. Construct `CaptureFrame` only after validating the exact dimensions, stride, format and byte count.

This prototype is acceptable for correctness experiments and potentially an explicitly throttled screenshot action. It must not be enabled for continuous recording until latency and presentation impact are measured and an approved non-blocking strategy exists.

### Stage B — recording-grade asynchronous path

Smithay's public `ExportMem` API does not expose a PBO/fence completion object for deferred CPU mapping. Do not wrap the synchronous copy in a background thread and claim that the compositor is non-blocking: the GLES context is owned by the Calloop thread and `GlesRenderer` is not `Send` or `Sync`.

Before implementation, inspect the exact Smithay 0.7 backend source and runtime GLES extension set for a supported asynchronous transfer mechanism. A custom GLES path is acceptable only if:
- it runs on the renderer-owning thread/context;
- it uses an extension actually present on the target context and driver;
- it fences GPU completion and polls without waiting;
- its staging buffers are bounded and retained until safe retirement;
- it restores all GL state changed through `GlesRenderer::with_context`;
- it never lets a capture worker call into the renderer or EGL context.

If the available GLES2 extension set cannot provide a reliable asynchronous path, keep screenshot capture as a separately scheduled synchronous operation or evaluate a compositor-mediated DMA-BUF/PipeWire route. Do not silently downgrade recording to blocking readback.

## 7. Backpressure and resource lifecycle

Use a small per-output target pool. A target lease is returned only after the render/readback operation no longer references it. A full pool skips a capture frame. Output reconfiguration invalidates the old geometry key and retires targets after outstanding leases finish.

The CPU handoff remains `CompositorCapturePublisher::try_publish`. It must happen only after a fully-owned CPU buffer exists. Queue-full, contention, closed-session and unavailable errors are reported as dropped/failed capture delivery; they never trigger a retry loop on the render path.

Session stop/revocation closes new submissions immediately. GPU work already submitted must still be retired safely; closing `CaptureFrameInbox` is not proof that GPU resources are idle.

## 8. Implementation sequence

1. ~~Extract final GLES render-element preparation from `SmithayDrmOutput` without changing presentation behavior.~~ **Implemented:** `drm/smithay_output/scene.rs` now builds the ordered renderer-local element list separately from KMS submission.
2. ~~Add one offscreen target wrapper using Smithay 0.7 `Offscreen<GlesRenderbuffer>`.~~ **Implemented:** `gles/capture_target.rs`.
3. ~~Add a strict per-output target pool with count/byte limits and geometry-keyed retirement.~~ **Implemented:** `gles/capture_target_pool.rs` and `gles/capture_output.rs`.
4. ~~Render the same element list into the offscreen target only when a capture session leases a target.~~ **Primitive implemented:** `gles/capture_render.rs` and `gles/capture_output.rs`; active output-loop/session integration remains pending.
5. ~~Add a capability-checked `ExportMem` correctness prototype and record whether readback synchronizes.~~ **Prototype implemented:** `gles/capture_readback.rs`; mapping is synchronous and must remain off the continuous recording path.
6. Wire an explicit, authorization-checked screenshot request to the output-owning compositor thread. Initial adapter implemented in drm/smithay_output/capture.rs: it accepts only screenshot/display requests, checks the authenticated caller through AuthorizedCaptureProvider immediately before scene preparation, reuses the exact ordered output scene and returns an owned frame from the offscreen target. The request router must still verify that the selected DisplayId maps to this output before invoking the adapter.
7. Deliver the returned owned frame through the matching bounded session inbox and coordinate screenshot completion with the capture runtime.
8. Keep this prototype separate from continuous recording until an actual non-blocking transfer path is proven.
9. Add hardware validation for pixel correctness, frame pacing, memory bounds, resize/hotplug and revocation.

The target allocator, bounded pool, offscreen render helper, synchronous pixel export and first authorization-checked output screenshot adapter now exist. The adapter is not yet invoked by a portal/service, does not route DisplayId itself, and does not publish to the session inbox or finalize a screenshot session. No shell UI, portal, PNG encoder or GStreamer connection should be added before this renderer boundary is validated.


## 8A. Backdrop blur pipeline (separate from capture/readback)

The Acrylic backdrop effect is a compositor material pass, not an Aurea Capture
operation. It must not use `ExportMem` or map pixels to CPU memory.

Smithay 0.7 exposes the required renderer-owned primitives:
- `GlesTexture` can be used as both a sampleable texture and a bound render
  target through `Bind`/`GlesTarget`;
- `GlesFrame::render_texture_from_to` accepts a custom `GlesTexProgram`
  and typed `Uniform` values;
- `GlesRenderer::compile_custom_texture_shader` compiles the horizontal,
  vertical and color-adjustment stages already present in AureaOS.

The safe pass graph is:
1. Capture only the layers behind a specific translucent surface into a
   sampleable scene texture. Exclude that surface and all foreground content.
2. Downsample into a bounded intermediate texture (half width and height is
   the initial balanced tier; this reduces blur sampling and storage to one
   quarter of full-resolution pixels).
3. Render the horizontal Gaussian pass into a distinct texture.
4. Render the vertical Gaussian pass into a third texture, then apply restrained
   saturation/tint while compositing the material into the surface bounds.
5. Draw the panel contents, text, icons and controls normally above the
   material result.

Never sample from the same texture currently bound as the render destination.
The intermediate targets must be distinct, renderer-local, dimension-keyed and
included in the existing per-output byte budget. A single full-resolution
capture target is not sufficient for a separable blur pipeline.

The first integration should operate on explicitly declared compositor-owned
floating surfaces (Launcher, Quick Settings and Dock panels), not every Wayland
application surface. Reuse the same cached background snapshot for overlapping
surfaces in one frame when their behind-scene is identical; invalidate it on
scene damage, output transform/scale changes, wallpaper transitions or window
movement. Clip final sampling to the panel rectangle plus the blur kernel's
support radius to avoid edge bleed. Use the opaque semantic surface fill when
the shader, target allocation or material policy is unavailable.

Do not enable the pipeline merely because shader compilation succeeds. It is
active only after the scene-capture, downsample, horizontal, vertical and
panel-composite stages are connected and validated on the GLES owner thread.


### 8B. Implemented bounded backdrop processing primitive

The renderer-local backdrop manager now allocates a four-target set per output:
- one full-resolution scene capture texture;
- one half-resolution downsample texture;
- one half-resolution horizontal-blur texture;
- one half-resolution final texture.

The set is admitted as a whole against a four-target, 64 MiB per-output budget
using checked byte arithmetic. A size change replaces the set only after the
new geometry has passed the budget checks; partial allocations are dropped if
a later allocation fails. The processing method runs the downsample, horizontal
Gaussian and vertical Gaussian passes in order, rejects source/destination
texture aliasing, and applies the selected material's saturation, tint and
opacity in the final pass. Blur sampling distance scales with the material's
configured radius.

This is a renderer-side processing primitive, not yet a visible panel effect.
The active scene builder still needs to produce a behind-panel-only element
list for each floating surface, call capture/process at the correct point in
the output frame, and composite the resulting texture below the panel's sharp
foreground content. Until that integration is complete, the Launcher, Dock
and Quick Settings do not receive this GPU blur from this manager. Allocation
or shader failure must continue to use their existing opaque material fallback.

## 8C. Floating-panel composition boundary

The current shell artwork has two distinct composition patterns, and the blur
integration must respect both rather than treating every panel as one texture.

- Launcher: its panel plate, decorative photograph and launcher content are
  uploaded as separate artwork elements. This gives the compositor a natural
  boundary for placing a backdrop material below the decorative/content layers.
- Dock: the plate, shadow, favorite well and application icons are separate
  elements. The material belongs between the Dock shadow and the sharp plate/
  foreground layers; it must not replace the favorite well or icon content.
- Quick Settings: its rounded plate is generated by
  `quick_settings_surface_snapshot`, while `overview_panel_snapshot` supplies
  a transparent foreground containing sharp labels and controls. The output
  prepares wallpaper and desktop/window layers first, captures that ordered
  background into the output-local target, runs the GPU downsample/blur/tint
  passes, then inserts a panel-cropped processed texture between the shadow
  and the plate/foreground. Capture occurs before the cursor and later overlay
  layers are appended. If capture, processing or shader setup is unavailable,
  the panel uses its opaque material fill. Other active panels still use
  combined snapshots and do not yet consume the live backdrop.

### Required refactor before enabling panel blur

1. Split active-panel artwork into a surface/material layer and a foreground
   content layer. Keep text, symbols, toggles, sliders, hit targets and focus
   indicators in the foreground layer. Preserve the existing semantic layout
   and hit-test geometry.
2. Keep the opaque surface as a complete fallback. When backdrop processing
   fails or reduced transparency is active, draw the opaque surface in the
   same bounds without changing foreground composition.
3. Build the behind-panel scene from the already prepared wallpaper, desktop
   and window layers. Do not include the panel, Dock/Launcher overlays,
   cursor, display-color overlay or any foreground element in its own capture.
4. Insert the processed texture at the panel's physical bounds and scale,
   clipped to its rounded panel geometry. Composite the surface tint and border
   exactly once; do not stack the existing opaque fill over the blur result.
5. Keep the foreground content and native cursor sharp and preserve their
   current z-order. Animate the panel, shadow and backdrop crop from the same
   transform so they cannot drift apart during opening/closing.
6. Invalidate the backdrop when any behind-panel element changes, including
   window damage/movement, wallpaper transition, output scale/transform or
   display mode. Reuse a capture only when its background scene and crop are
   identical.

The Quick Settings surface/content boundary is now implemented. Its material
plate and sharp foreground are separate textures and share the same transition
transform. The other active panels still require this refactor. The live
backdrop texture is not yet inserted; the split is the prerequisite that makes
that next integration safe.

## 9. External API references

The design is based on the Smithay 0.7.0 documentation:
- Renderer traits: `Offscreen`, `ExportMem`, `FrameContext` and `Renderer`.
- GLES renderer: `GlesRenderbuffer`, `GlesTarget`, `Offscreen<GlesRenderbuffer>`, `ExportMem` and renderer capabilities.
- `GlesRenderer` is explicitly `!Send` and `!Sync`; its context is thread-affine.

See the Smithay 0.7.0 API documentation at https://smithay.github.io/smithay/smithay/backend/renderer/index.html and https://smithay.github.io/smithay/smithay/backend/renderer/gles/struct.GlesRenderer.html.


## 10. Shared scene preparation milestone

The ordered GLES element preparation has been extracted to `drm/smithay_output/scene.rs`. `SmithayDrmOutput::render_wayland_surfaces` now calls this helper and then passes the returned list to the existing Smithay `DrmCompositor` presentation path. The extraction preserves the current ordering of application surfaces, desktop artwork, Launcher, Dock, context menu, panels, workspace effects, previews, tab strips, window captions, cursor, wallpaper and display-color overlay.

The helper does not submit frames to KMS and returns the renderer-local elements plus wallpaper-presence metadata. The offscreen path reuses this single composition implementation: `GlesCaptureOutput::capture_frame` leases a bounded target, renders the ordered elements and returns an owned CPU `CaptureFrame` after synchronous readback. This is an explicit screenshot/correctness operation, not an automatic second presentation path or continuous recording pipeline.


## 11. Authorization-checked output screenshot adapter

The active Smithay output module now has a separate capture.rs responsibility. Its explicit capture_screenshot operation accepts an authenticated application context, a screenshot request and the trusted AuthorizedCaptureProvider. It rejects recording, window and region requests, checks the caller's current screen-capture grant before preparing the scene, then reuses the same ordered GLES scene preparation as physical output presentation and renders/readbacks through the output-local bounded offscreen target.

The operation is not called by the normal DRM frame loop and cannot silently turn on continuous capture. The service/router still owns mapping the requested DisplayId to the correct physical output, associating the result with the correct session, publishing it into the bounded inbox and completing the screenshot workflow. The current synchronous readback can block and remains screenshot-only. No tests, formatting, build, cargo check, CI or ISO build were run for this integration.


## 8D. Quick Settings Acrylic rounded-corner composition

Quick Settings captures only the prepared scene behind the panel. Its final
vertical blur pass receives the animated panel rectangle and the shared
`RadiusRole::Panel` radius, then applies a rounded-rectangle alpha mask to the
processed backdrop texture. The current canonical radius is 12 logical pixels:
a deliberate middle ground aligned with Windows 11's medium corner language,
not a sharp rectangle and not an exaggerated pill-like curve. Coordinates are
normalized against the shorter output dimension and corrected for output aspect
ratio so the radius remains circular on wide or portrait displays.

The mask affects only the backdrop layer. The panel plate/border and separate
foreground content are composed afterward and remain crisp. Processing occurs
after the animated panel geometry is resolved, ensuring the mask follows its
current position and scale. If shader processing or capture fails, the panel
uses its opaque semantic fallback. This path is currently connected to Quick
Settings; other floating surfaces should reuse the shared mask/material
contract rather than creating independent corner recipes.
