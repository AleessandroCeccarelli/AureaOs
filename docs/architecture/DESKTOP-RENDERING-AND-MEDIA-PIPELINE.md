<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Desktop Rendering and Media Pipeline

## Purpose

This document records the implementation state and boundaries for the first usable AureaOS desktop: wallpaper, native desktop items, mapped Wayland windows, and pointer interaction. It distinguishes code present in the repository from behavior that has been validated on physical hardware.

## Platform and engineering constraints

- Fedora Linux 45 is both the target system and the reference native development/build environment for Roma 1.0. The host desktop environment is not copied into the target image.
- The compositor uses Smithay and Wayland, with Smithay GLES2 through EGL as the sole renderer and presentation path. No Pixman or other software-renderer fallback is planned; hardware without working GLES2/EGL + DRM/KMS is unsupported for Roma 1.0. Historical OpenGL ES sections below are inventory only, not current implementation guidance. X11 and XWayland are excluded.
- Keep modules small and single-purpose. The compositor owns GPU resources and presentation, not file discovery or media policy.
- Decode and asset preparation must stay off the render thread. Queues and memory budgets must be bounded.
- New native packages require Fedora availability, licensing, build-time/runtime classification and least-privilege review before adoption.
- Do not add a permanent daemon where an in-process bounded worker is sufficient.


## Graphics migration status — 30 November 2026

The approved target architecture is Smithay GLES2/EGL as the sole renderer and presentation path. No Pixman or other software-renderer fallback is planned. Historical OpenGL ES implementation notes below are retained only as an inventory of removed legacy behavior and must not be read as current implementation guidance.

The current GLES path includes a per-DRM-node Smithay GLES renderer and a `SmithayDrmOutput` adapter based on Smithay 0.7 `DrmCompositor`, `GbmAllocator` and `GbmFramebufferExporter`. It takes the fallback desktop color from the immutable `RenderScene` snapshot and renders mapped Wayland toplevel/popup surface trees, decoded wallpaper, the native context menu, desktop selection outline and native cursor as Smithay GLES render elements. Desktop icon artwork and remaining shell layers still require a separate source audit; do not infer completion from the selection outline alone.

**The source-level live dispatch path is now connected, but is not hardware-validated.** Published outputs are handed from the legacy surface manager to per-output `SmithayDrmOutput` presenters; the server renderer routes pending scenes through the matching GLES backend; and DRM VBlank events are routed to the presenter owning the matching CRTC. The registry rejects duplicate output/CRTC ownership. On VT pause, every Smithay presenter now calls Smithay `DrmCompositor::clear()` while libseat still grants DRM access; presenter/GBM resources are dropped only after all KMS planes report successful disable. If any disable fails, the registry retains every presenter and the graphics resources are deliberately retained rather than risking buffers still being scanned out. Native connector timings are retained by each presenter. Before rendering a requested logical mode, the presenter resolves it to exactly one native DRM timing and calls Smithay `use_mode`; ambiguous or missing mappings fail explicitly. A new frame is not rendered while the previous Smithay frame is awaiting its CRTC VBlank.

This remains an incomplete desktop renderer and must not be described as validated on a physical display. The active source dispatcher is Smithay GLES. Wallpaper, mapped Wayland surfaces, context menu, selection outline and native cursor are connected to the GLES output adapter; desktop icon artwork and display-color processing remain outstanding or require verification. The unregistered OpenGL ES source tree, shaders and tests have now been removed. The custom CPU/GBM presentation lifecycle has also been removed; the Smithay presenter owns presentation and the DRM surface manager retains only pre-handoff discovery/ownership/recovery/cleanup. KMS teardown/drop semantics, logical/physical mode-change transaction, hotplug and VT pause/resume still require grouped CI and hardware validation.

## Current first-desktop video/rendering status — 2 December 2026

The active source path is Smithay GLES2/EGL → per-output Smithay `DrmCompositor` → GBM swapchain/framebuffer export → DRM/KMS queue → matching CRTC VBlank completion. Startup, Udev output reconciliation and libseat resume construct the per-output presenters after logical Wayland outputs are published. The dispatcher refuses enabled outputs without a presenter; the notifier completes only the presenter matching the DRM node and CRTC. Shutdown and VT pause disable KMS planes before releasing presenter, GLES and GBM ownership.

The active Smithay scene adapter currently submits mapped Wayland surface trees, the decoded default wallpaper, native desktop artwork/overlays and the compositor-owned native cursor. Wallpaper JPEG decoding and Xcursor file parsing run on bounded workers. Their decoded CPU assets are imported into each renderer's GLES context on the Calloop/render thread through Smithay `TextureBuffer::from_memory`; these current wallpaper/cursor adapters do not use a separate asynchronous GPU-upload-fence queue. A built-in arrow is available while the selected Xcursor asset is being decoded. The event loop requests frames while wallpaper decoding, cursor warm-up or cursor animation requires them.

**What is proven by source inspection:** the frame dispatcher, output presenter ownership, scene element composition, initial redraw scheduling, matching-VBlank completion and safe teardown are connected in source.

**What is not yet proven:** successful Fedora 45 compilation of the current tree, a successful current CI run, a bootable current ISO, a real KMS frame on the Lenovo, visible wallpaper, visible/moving cursor, and VT/hotplug recovery on physical hardware. Do not mark the block complete until the actual ISO is booted and both wallpaper and physical pointer are observed on the target display.

The release target remains deliberately narrow: first obtain a stable wallpaper frame and a visible, moving pointer. Desktop icons, shell panels, display color effects, Pixman and unrelated media playback are not prerequisites for that first-screen milestone.

## Current implementation

### Desktop appearance and wallpaper

Implemented in the compositor:

- `DesktopManager`, Light/Dark theme tokens, fallback background color and immutable per-frame `DesktopSnapshot`.
- `WallpaperManager`, embedded `WallpaperAsset`, bounded JPEG header/dimension validation, `WallpaperPixels` RGBA8 validation and Fill/Fit/Stretch/Center geometry.
- `aurea-media`, a separate workspace crate with a private TurboJPEG C shim and Rust-facing decode API. JPEG decoding runs on a named worker thread with a one-request waiting queue and explicit compressed-input, dimensions, pixel-count and output-memory limits.
- `WallpaperDecodeService` tracks selection revisions, polls without blocking, discards stale results and distinguishes temporary queue saturation from decode failure.
- A dedicated bounded OpenGL ES wallpaper texture cache owns pending uploads until their fences complete. A texture is exposed only when its asset/revision is still selected.
- The OpenGL ES frame path polls decode/upload work without waiting, draws the wallpaper after the fallback clear and before Wayland surfaces, and retains the native cursor above the scene. Removing the selected wallpaper clears its visible cached texture.
- Wallpaper fit geometry is calculated per output in physical target coordinates; the wallpaper uses its own shader/push-constant ABI and does not reuse fake Wayland surface IDs.

**Validation boundary:** the repository contains a native DRM test from 2026-11-21 (build revision `63196256`) that recorded an active libseat session, one discovered DRM device/output, two completed output-render calls on the `cpu-compatibility` path, and the now-deleted synthetic Welcome Wayland test client, which received XDG configure and submitted its initial SHM frame. This is historical evidence only that the old demo client reached frame submission; it is not evidence of the native AureaOS desktop scene being presented; it is not a screenshot or independent confirmation that the image was visibly presented on the physical monitor, and it does not validate the current source after the subsequent pointer/session changes. A separate 2026-11-20 run failed all negotiated OpenGL ES/KMS linear scanout allocations with `ERROR_FORMAT_NOT_SUPPORTED`. The TurboJPEG ABI probe passed in Fedora Linux 45 and Fedora GitHub Actions containers; that validates the exercised native ABI path, not the complete Rust production integration. The current Rust integration and OpenGL ES/KMS presentation still require the agreed grouped verification on Fedora.

### OpenGL ES composition and failure handling

The existing renderer retains separate ownership for Wayland SHM textures, wallpaper textures and the native cursor. Uploads are fence-backed and asynchronous where implemented. Descriptor resources remain frame-scoped until GPU completion is established.

OpenGL ES `ERROR_DEVICE_LOST` is propagated as a fatal typed condition through the reviewed wallpaper, SHM, cursor-upload and scanout paths. The current policy is fail-stop: do not attempt a CPU fallback that still depends on the lost logical device, and do not retire GPU/KMS resources while completion is uncertain. Full device recreation is not implemented.

### Native desktop items

The technology-independent desktop API already defines:

- Stable `DesktopItemId`, item kinds (File, Folder, Application, Trash) and logical positions.
- Desktop preferences and visual grouping.
- `DesktopRect` and deterministic `DesktopHitTest`, including overlap ordering and logical-coordinate semantics.
- A compositor-owned `DesktopItemsSnapshot` captured into `RenderScene`.

The native OpenGL ES composition path does **not** yet draw desktop item icons. A first per-output geometry module converts each item's global logical position into physical output geometry, applying integer/fractional scale, output transform and clipping. It uses a 64-logical-pixel icon destination and skips invalid/off-output entries independently. Desktop hit testing is connected to primary pointer presses on the empty desktop: mapped Wayland surfaces retain focus/raise precedence, and a click outside a window selects or clears the item in Shell state. The compositor-to-shell channel also publishes a shared selection projection; the shell mirrors it into `DesktopState`, and each `DesktopItemsSnapshot` copies the selected identifier for the frame. Per-output `DesktopItemDrawGeometry` carries an `is_selected` flag. This is data plumbing only: no OpenGL ES draw pass consumes that flag yet, so no visible highlight or native icon rendering is claimed. A separate monotonic click tracker recognizes a same-item double-click and emits a semantic activation intent. Actual file/application launching is not implemented. Do not treat source tests as proof of end-to-end interaction on hardware.

### Pointer, output hotplug and session lifecycle

- Relative motion, buttons, axes/scroll and touchpad gestures arrive through libinput/Smithay.
- Pointer coordinates are global logical coordinates and are constrained to the union of enabled output rectangles. Gaps resolve to the nearest output edge.
- Primary-button presses focus/raise a Wayland toplevel when a surface is hit; otherwise they run desktop item hit testing. The event is still forwarded through the Wayland pointer. Double-click activation is emitted as a semantic intent only; the Files/Shell launch service is not connected yet.
- Native cursor geometry is resolved per output using logical position, cursor scale, target scale/fractional scale and output transform.
- Output reconciliation refreshes pointer focus and requests frames. DRM-device removal unregisters its outputs and attempts to place the pointer on the primary remaining output.
- On libseat pause, input events are ignored; KMS surfaces are cleared before graphics resources are released. On activation, GBM/OpenGL ES/KMS and deferred outputs are restored before the pointer is centered on an enabled output.

**Known limitation:** centering is deliberately skipped while a client owns an active pointer grab. The pointer is constrained on subsequent physical motion, but the end-of-grab transition after removal of the output under the pointer still deserves a focused lifecycle review. No hardware hotplug/session-switch validation is recorded.

### Trash artwork and raster assets

Approved SVG artwork remains the canonical editable source. The compositor does not contain a runtime SVG renderer, and librsvg is not approved as a core runtime dependency because of its wider Cairo/GLib/Pango dependency footprint.

The generated icon directory currently contains its README but no generated raster icon set. A deterministic SVG-to-RGBA8 host pipeline is now committed: existing rsvg-convert produces temporary PNGs and a bounded Python standard-library converter validates and strips them to tightly packed raw RGBA8. It creates 64, 96, 128 and 192 pixel variants for a 64-logical-pixel icon. The pipeline has not yet been executed or visually validated.

A dedicated compositor-side OpenGL ES texture cache has now been added for native desktop artwork. Its identity is independent from Wayland `ObjectId` values and includes an approved asset identifier, revision and raster pixel size. It enforces a 32-texture / 16 MiB resident budget and a two-batch / 8 MiB in-flight upload budget, validates square dimensions up to 256 pixels, and retains pending resources until upload fences complete. This is cache infrastructure only: no generated icon bytes are available yet, and the cache is not connected to the frame renderer or desktop item geometry.

## Linux and Fedora integration

### JPEG codec

The TurboJPEG ABI probe has exercised:
- Fedora Linux 45: use Fedora RPM packages `turbojpeg-devel` and `turbojpeg`; do not use Debian package names.
- Fedora: `libjpeg-turbo-devel` and `turbojpeg-devel`, version `3.1.4.1-2.fc45`.

Both container jobs passed the probe's compile, SONAME and real-wallpaper decode checks. The runtime library is distinct from the development headers. Keep the native adapter isolated; do not add a general-purpose Rust image stack for the initial JPEG-only requirement.

### Shader compiler

`GLES shader tooling` is the Fedora Linux 45 package providing `GLES shader validation tools` and is build-time only. Do not include shader compiler tools in the installed runtime image without a separate reason.

### Linux desktop interoperability

Use established FreeDesktop/XDG conventions where appropriate:
- Desktop Entry for application metadata and launch.
- Icon Theme conventions for icon lookup and fallback.
- Shared MIME-info for file type identification.
- Thumbnail Managing Standard and registered thumbnailers.
- Trash specification and XDG Base Directory locations.
- Wayland protocols and Smithay/libinput for surfaces, input and outputs.

These specifications do not supply a complete desktop shell or native desktop-icon renderer; AureaOS owns those product-level components.

## Ownership boundaries

- **Aurea Background:** wallpaper selection, layout and policy. Decode delegated to Aurea Media; render consumes completed texture state.
- **Aurea Media:** bounded in-process decode/asset worker. No compositor, Smithay or OpenGL ES dependency.
- **Aurea Desktop Items:** item model, placement, hit testing and interaction state. Not a file manager or Dock.
- **Aurea Files:** filesystem operations, MIME/open-with, thumbnails and Trash service.
- **Aurea Shell:** Dock, launcher, panels, notifications and user-facing controls.
- **Aurea Compositor:** Wayland surfaces, outputs, pointer routing, hit-test handoff, OpenGL ES composition and presentation.


### Native cursor texture ownership

The compositor-owned arrow texture and its asynchronous upload fence are isolated in `OpenGL ES/native_cursor_texture.rs`. The resource owns only its texture and pending upload lifecycle; `surface_pipeline_cache.rs` delegates cursor preparation and exposes the ready texture. This keeps cursor upload/error handling out of the general surface-pipeline coordinator.

### Trash service module boundaries

The home Trash implementation keeps filesystem operations in `trash/service.rs`. Calendar conversion for the freedesktop `.trashinfo` deletion date is isolated in `trash/timestamp.rs`; metadata parsing and serialization remain in `trash/metadata.rs`. Public service behavior is covered from `components/aurea-desktop/tests/trash_service.rs`, rather than embedding a large test module inside the service implementation. This keeps the service focused on directory operations, entry lifecycle and state snapshots.

### Desktop icon asset resolver

A compositor-owned descriptor module now maps the existing desktop model's Trash item to the six approved SVG-derived variants:

- Light/Dark appearance × Empty/PartiallyFull/Full contents.
- Raster variants: 64, 96, 128 and 192 pixels for the 64-logical-pixel destination.
- The resolver chooses the smallest available raster that covers the effective output scale: 1x up to 1.0, 1.5x up to 1.5, 2x up to 2.0, then 3x. Non-finite scale values fall back conservatively to 1x.
- Stable cache identity: asset ID, content revision and raster pixel size.
- Repository-relative generated asset path matching the host export script.
- RGBA8 bytes are passed through the existing checked `ShmBufferSnapshot::from_rgba8` constructor before they can become a OpenGL ES cache request.

The visual state is now a technology-independent `DesktopTrashState` in `aurea-desktop-api`. The desktop model owns it and `DesktopItemsSnapshot` captures it for the render frame. Aurea Shell reuses the same enum, and the Trash service exposes an explicit conversion from its `TrashVisualState`. The compositor still does not query the filesystem: the application composition root must pass the service snapshot into the shared desktop model. No watcher or automatic refresh loop is claimed.

File, Folder and Application entries deliberately return no icon descriptor because their canonical AureaOS artwork and MIME/application lookup are not yet approved or integrated.

This is metadata and validation infrastructure only. The 24 raw RGBA8 files have not been generated, loaded or visually inspected. No icon is drawn yet. The shared texture key lives in the desktop module so the model/asset contract remains available when the optional OpenGL ES feature is disabled.

## Rendering order

1. Clear output to the selected theme fallback color.
2. Draw the selected wallpaper texture using per-output fit geometry and clipping.
3. Draw native desktop items once their raster assets and geometry are ready.
4. Draw mapped Wayland surfaces in stacking order.
5. Draw the native pointer/cursor above the scene.
6. Apply the existing output color pass and present through DRM/KMS.

Do not regress Night Light, output transforms, fractional scaling, scanout synchronization or GPU resource lifetime while extending the pipeline.

## Next implementation sequence

1. Execute and visually inspect the deterministic SVG-to-RGBA8 pipeline on Fedora; verify all 24 outputs, alpha edges, theme contrast and optical alignment.
2. Generate and visually inspect the static RGBA8 assets on Fedora; do not commit unverified binary output.
3. Add a small compositor-owned asset descriptor that maps desktop item kind/theme/state to approved raw RGBA bytes and creates validated snapshots.
4. Connect the per-output icon geometry module to the dedicated texture cache and draw items between wallpaper and Wayland surfaces.
5. Connect the existing `DesktopHitTest` logical geometry to pointer input only after the icons are visible. Preserve Wayland surface focus/raise precedence and forward events normally.
6. Add selection, single/double-click and context-menu semantics through explicit desktop interaction contracts; keep file opening and application launch in Aurea Files/Shell, not in the compositor.
7. Review active-grab completion when an output disappears, then validate hotplug/session pause/resume on hardware.
8. Run the agreed grouped Cargo formatting/check/test and visual validation on Fedora. Do not run builds/tests for every small source correction.

## Explicit non-goals

- No ISO generation during desktop development.
- No X11, XWayland or OpenGL.
- No GNOME/KDE desktop dependencies.
- No runtime SVG engine added solely for static icons.
- No permanent background daemon without measured need.
- No copying COSMIC implementation code or assets.
- No unrelated compositor or OpenGL ES restructuring.

## Verification limits

Repository inspection and the recorded container ABI probe do not prove that the desktop boots, that the wallpaper is visible on the user's hardware, that all OpenGL ES paths work on the AMD Stoney GPU, or that hotplug/session restoration is correct in a live session. Those remain explicit validation tasks.


### Native cursor error contract

The native cursor upload lifecycle reports an explicit empty-result error rather than synthesizing a OpenGL ES driver error. The surface composition layer consumes the extracted `NativeCursor` cache error and retains the underlying SHM texture error classification, including device loss. This keeps upload-contract failures distinct from OpenGL ES command failures.


### Initial Trash state flow

At session startup, the Aurea Desktop composition root reads one snapshot from the home Trash service and passes only the resulting `DesktopTrashState` through `WaylandCompositorFactory` to the compositor’s shared desktop item model. The compositor never scans Trash directories or owns filesystem policy. If the initial service read fails, startup continues and records a warning.

This is an initial snapshot only. Live refresh after file deletion/restoration still requires a session-owned watcher or polling service; the current implementation does not claim automatic updates.


### Desktop item selection input flow

The primary pointer-button path gives mapped Wayland surfaces precedence. When no client surface is hit, the compositor converts the global pointer location to logical integer coordinates and uses the shared `DesktopHitTest` contract with the desktop icon logical dimensions. It emits either `DesktopItemSelected { id }` or `DesktopSelectionCleared` through the existing compositor-to-shell interaction channel. The channel carries a small `DesktopSelectionController` backed by `Arc<RwLock<Option<String>>>`: successful selection events publish the frame projection immediately, avoiding a race with the click-triggered redraw, while `ShellRuntime` mirrors the same value into `DesktopState`. The compositor only reads an owned string snapshot; it never holds the lock during rendering.

`DesktopItemsSnapshot` copies the selected identifier once per frame, and per-output geometry marks the matching item with `is_selected`. This establishes the path from Shell state to OpenGL ES frame preparation, but the OpenGL ES draw pass does not consume the flag yet. The visual selection treatment remains pending. A compositor-owned `DesktopClickTracker` recognizes a second click on the same item within 400 ms and within 4 logical pixels. It uses monotonic `Instant` timestamps and has no timer or polling loop; clicking a window or empty desktop cancels the pending first click. A recognized double-click emits `DesktopItemActivated { id }` after the selection event.

The shell retains activation as a semantic pending action, but does not launch files or applications. Resolving desktop entries, permissions and launch policy belongs to the Files/Shell service layer and is not implemented by this tracker. No icon drawing or visible selection highlight is claimed yet.

## Desktop item presentation ownership contract

The desktop presents every supported item category through one native item pipeline. Trash is one item kind, not a special renderer or the definition of the desktop architecture.

- **Aurea Shell / Desktop experience:** owns user-facing presentation policy: exposed entries, arrangement preferences, labels, selection UX, drag/drop policy, context-menu intent and activation intent. It does not issue OpenGL ES commands or own GPU resources.
- **aurea-desktop-api:** owns technology-independent contracts: stable IDs, item kinds, resource references, logical positions, preferences, selection and activation events. It must not depend on Smithay, OpenGL ES, filesystem implementations or Fides internals.
- **Aurea Files / filesystem services:** discover entries and provide authoritative metadata, MIME type, thumbnails and file operations. Fides is the user-facing file manager, not the desktop icon renderer.
- **Trash service:** owns Trash contents, state calculation, delete/restore/empty operations and refresh notifications. It exports semantic state/data; it does not draw the Trash icon.
- **Icon and theme asset service:** resolves approved artwork for item kind, MIME/application identity and theme, and supplies validated raster data. It does not decide placement or perform file operations.
- **Aurea Compositor:** owns output-specific physical geometry, clipping, GPU texture lifetime, OpenGL ES draw commands, frame ordering and presentation. It consumes immutable item snapshots and prepared visual assets. It must not scan directories, infer MIME types, count Trash entries, launch applications or implement file-management policy.

The frame data flow is one-way: Shell and services publish semantic desktop state through aurea-desktop-api; the compositor captures an immutable snapshot, resolves output geometry and draws prepared assets. Pointer hit testing may identify an item and return a semantic selection/activation event, but opening a file or launching an application remains a Shell/Files responsibility.

### Common item rendering contract

The native item renderer must support File, Folder, Application and Trash through one common visual-entry pipeline:
- Trash artwork depends on Empty/PartiallyFull/Full semantic state and theme.
- Folder artwork uses a canonical folder asset.
- File artwork uses authoritative MIME metadata, not filename extension alone; a generic-file fallback is required.
- Application artwork is resolved from desktop-entry/application identity, with a generic application fallback.

The renderer receives a resolved asset key and immutable pixel snapshot. It does not inspect URI strings to guess file types. Asset I/O, decoding and raster preparation stay outside the frame-critical path; OpenGL ES uploads remain bounded, asynchronous and fence-owned. A missing optional icon must not prevent other items, windows or the pointer from rendering.

### Current implementation boundary and next sequence

The shared API defines all four item kinds, but the compositor snapshot and geometry are preparatory. The icon resolver currently resolves Trash only; File, Folder and Application have no approved asset mapping. The dedicated OpenGL ES icon cache is not fed by generated assets and is not connected to the draw pass. Selection and double-click intent reach Shell, but there is no visible icon or selection highlight yet, and no file/application launch implementation.

Repository-relative Trash asset paths are suitable for source export, not a finalized installed runtime lookup contract. Before frame integration, define one explicit asset-root/packaging contract and pass it into an asset loader. Do not rely on process working directory or perform filesystem reads inside render_frame.

1. Finalize the installed asset-root contract and generate/visually inspect the 24 Trash RGBA8 variants on Fedora; do not add unverified binaries.
2. Add a small asset loader that reads validated raw RGBA8 data outside the render loop and reports missing/corrupt assets without aborting the desktop session.
3. Complete item-to-asset mapping for Trash, Folder, File and Application using MIME/application metadata supplied by services.
4. Prepare per-output geometry and texture requests from the immutable snapshot, then connect the dedicated bounded OpenGL ES icon cache.
5. Extract icon drawing and selection treatment into focused modules; keep surface_compositor.rs an orchestrator. Draw wallpaper, desktop items/selection, Wayland surfaces, pointer, then display color.
6. Add live item discovery and Trash-state updates through service/API notifications. Keep filesystem watchers and policy outside the compositor.
7. Connect activation to Shell/Files operations. The compositor emits semantic intents only.
8. Run one grouped Fedora verification/visual session after this implementation block; do not build, test or run rustfmt after every small edit.


## First usable desktop milestone — 24 November 2026

The immediate implementation target is intentionally narrower than the long-term item contract above. The first usable desktop must contain only:

- the desktop background (solid color or the currently selected wallpaper);
- the native pointer, with movement, primary/secondary buttons, double-click recognition and wheel input;
- one Trash icon at the upper-left desktop position, already defined by the desktop model as global logical coordinates (32, 32);
- visible selection feedback when the Trash item is clicked.

Files, folders, application icons, context menus, drag-and-drop and opening/launching items are explicitly deferred. The shared item model may retain its future-facing variants, but this milestone must not implement speculative rendering or filesystem behavior for them.

### Implementation gate

The Trash resolver and bounded OpenGL ES cache exist, but the 24 generated RGBA8 variants are not yet present/verified. The export script must be run on Fedora and the outputs inspected before the icon is integrated. Runtime loading must use an explicit installed asset root and happen outside the frame-critical path; repository-relative paths and current-working-directory assumptions are not acceptable.

The renderer integration must preserve the common frame order: background/wallpaper → Trash artwork and selection treatment → Wayland surfaces → pointer → display-color transform → presentation/readback. Both direct OpenGL ES and CPU-upload compatibility paths already share the composition path, so the icon pass must be inserted there once, not duplicated per backend.

No claim is made that the Trash is visible or that the desktop is hardware-validated until the asset pipeline and draw pass are connected and the grouped Fedora visual test succeeds. Build, tests and rustfmt remain grouped into the agreed verification session rather than being run after each edit.


### Desktop asset loader boundary

Added a small loader that accepts an explicit asset root, rejects absolute/parent-traversal paths and validates loaded bytes through the existing RGBA8 snapshot constructor. The application composition root has not selected the installed runtime root and the renderer does not call this loader yet. It is staged groundwork only; no frame-loop filesystem access or new dependency was introduced. No build, tests, rustfmt or CI were run.

### Pointer selection and context-menu status — 25 November 2026

The native pointer-button handler now routes clicks on the empty desktop through `select_desktop_item_at`. Primary click selects/clears and retains the existing same-item double-click activation intent. Secondary click selects/clears first, then sends `ShowContextMenu` with global logical pointer coordinates. Mapped Wayland windows keep precedence and continue to own their context menus.

The Shell model records `DesktopPanel::ContextMenu` and its requested position, but there is not yet a rendered menu surface or actionable menu entries. Do not claim the context menu is visible. The selection visual treatment also remains pending in the OpenGL ES desktop-item draw pass. Commit: `80483c23`.


### Desktop context menu placement and presentation boundary

The compositor-to-shell interaction now carries the pointer anchor in global logical coordinates, and the shell retains it while the context-menu panel is active. The shared desktop API also provides output-constrained placement: the presentation layer supplies the measured menu size and the logical bounds of the output under the pointer; placement keeps the complete menu visible by shifting it left/up at right/bottom edges. It rejects zero-sized or oversized layouts rather than returning clipped or overflowing geometry.

This paragraph records the earlier presentation proposal and is superseded by the compositor-owned OpenGL ES overlay decision made on 25 November 2026. Shell remains the semantic owner of the panel state and commands; it does not need a separate Wayland client for this first native context menu. The compositor receives only an immutable layout/theme snapshot and draws approved raster artwork through its existing OpenGL ES texture pipeline. The four menu commands remain semantic intents: their real service dispatch is still pending, so visual presentation does not mean the actions are complete.


### Desktop context-menu OpenGL ES overlay — 25 November 2026

The desktop context menu now follows the compositor-owned native artwork path rather than creating a client Wayland surface:

- `RenderScene` carries the output-constrained logical menu layout and the current desktop theme.
- `OpenGL ESSurfacePipelineCache` loads the selected RGBA8 asset lazily on first use from `AUREA_HUMAN_INTERFACES_ROOT` (default `/usr/share/aureaos/human-interfaces`). The file is validated by the existing explicit-root asset loader, retained as a CPU snapshot, and uploaded through the bounded desktop-artwork OpenGL ES cache. Frame rendering does not read the filesystem.
- The existing premultiplied-alpha textured pipeline is reused. The overlay is drawn after mapped Wayland surfaces and before the cursor, with output-local physical coordinates derived from each target's logical origin and effective scale. The scissor clips the 256px artwork canvas to the current output.
- Development checkouts must set `AUREA_HUMAN_INTERFACES_ROOT` to the repository's `aurea-human-interfaces` directory. Installed packages use `/usr/share/aureaos/human-interfaces`.
- The menu is still conditional on the generated light/dark RGBA files. Run `tools/assets/render-context-menu.sh` before launching the compositor. Missing artwork is reported once and leaves the menu artwork undisplayed; it does not abort compositor startup.
- Source-level geometry tests cover 1x, 2x and unrelated-monitor clipping. No Cargo build, rustfmt, check, tests or visual validation have been run. The next grouped Fedora session must generate the RGBA assets, run the agreed verification suite, and inspect both themes at mixed output scales.
- The shared PNG exporter converts PNG's straight alpha to premultiplied RGBA8 to match the existing OpenGL ES blend state (`ONE`, `ONE_MINUS_SRC_ALPHA`). This applies consistently to compositor-owned icon artwork, not only the context menu.


## Native pointer rendering

The compositor owns a small high-contrast 32×32 RGBA arrow for the default named cursor. RenderScene derives its top-left origin from the seat pointer location and the arrow hotspot; output geometry applies each monitor's logical origin, integer or fractional scale, transform and clipping. A client-provided Wayland cursor surface instead follows its committed hotspot and is composited above desktop overlays; the compositor-owned arrow is drawn last when the cursor status is a named cursor.

The native cursor texture is decoded and uploaded asynchronously, then cached for the OpenGL ES device lifetime. Startup output initialization can take longer than the decode warm-up, so the DRM builder explicitly starts a fresh three-second frame-scheduling window only after outputs are published and the pointer has been centered. This keeps requesting frames while the initial Xcursor asset is prepared, even if no input event follows boot. The cursor is positioned by the same seat pointer location updated by libinput motion, and each accepted relative motion requests output frames. These are source-level guarantees; physical movement, click, wheel, multi-monitor and hotplug behavior still require the grouped Fedora validation.


### Native Xcursor rendering — 26 November 2026

- `RenderScene` carries the named Smithay cursor role, global pointer anchor and desktop Light/Dark theme.
- `OpenGL ESNativeCursorTexture` resolves Xcursor files from `AUREA_CURSOR_THEME_ROOT` (default `/usr/share/icons`), decodes with the bounded internal parser, selects the closest raster size and retains the uploaded frame textures in the per-device cache.
- The native cursor draw uses the decoded image dimensions and per-asset hotspot. Missing files fall back to a raster-size-adjusted built-in arrow.
- The disposable Fedora ISO builder generates both SVG themes with `rsvg-convert` and the Fedora `xcursorgen` package, then stages only the resulting Xcursor files in `/usr/share/icons`; the target chroot contains no X11 build utilities and validates the canonical cursor payload.
- Current limitation: first-use file read/decode/upload still occurs synchronously on the render path; all selected frames are uploaded but only frame zero is drawn. Animation scheduling, asynchronous preparation, cache-budget review and physical fractional/high-DPI validation remain open. No build or test was run for this source change.

### Asynchronous native cursor loading and frame animation — 26 November 2026

- A bounded `aurea-xcursor-decode` worker performs file I/O, parser work and fallback raster generation away from the render callback.
- The compositor polls worker results and fence-backed OpenGL ES uploads. Cursor textures are exposed only after upload completion.
- Each Xcursor frame retains independent size, hotspot and delay metadata. Frame selection uses monotonic elapsed time.
- A small built-in high-contrast arrow is uploaded once per requested raster size and drawn immediately while the selected Xcursor theme asset is prepared asynchronously; the fallback cache is bounded to four sizes and the themed asset takes precedence once ready.
- The event loop requests 16 ms output frames while the animated `busy` cursor is selected and during a three-second first-use warm-up period. The warm-up is explicitly restarted after DRM/GPU discovery, output publication and successful startup pointer placement; this prevents slow device initialization from consuming the window before the first frame. The compositor requests output frames immediately so asynchronous decoding/upload can complete while the pointer is idle.
- Cache byte limits/LRU, reduced-motion handling, `left_ptr_watch` animation and physical validation remain open. No Cargo build or test has been run for this change.

- Follow-up: native cursor cache residency is capped at 32 assets / 16 MiB with LRU eviction. A single animation is capped at 4 MiB; oversized sequences keep their first frame.
- Added GPU-independent tests for per-frame delay selection, frame boundaries, loop wraparound and zero-delay normalization.
- The current manifest defines `busy` as 12 frames / 1100 ms; `left_ptr_watch` is a static image, so it does not need a frame scheduler.

### Native cursor locate trail — 26 November 2026

- A bounded three-position history is captured only while the compositor's shake-to-locate animation is active. Samples are throttled to 24 ms and fade over 220 ms.
- Render scenes carry immutable, newest-first snapshots. Output-local geometry reuses the native cursor's hotspot, effective output scale, transform and clipping rules.
- A dedicated fragment shader and cached OpenGL ES pipeline apply per-impression opacity through fragment push constants. Impressions are submitted oldest-first and the live native cursor is drawn last.
- The effect currently applies to the compositor-owned named cursor. Client-provided Wayland cursor surfaces are not converted into trail textures. Runtime visual validation and Fedora build/test verification remain pending.

### Native pointer presentation path audit — 26 November 2026

The compositor-owned named cursor is connected through the complete source-level rendering path: the DRM builder publishes outputs and centers the pointer before starting the initial warm-up; RenderScene snapshots the seat location and cursor role; the OpenGL ES surface compositor ensures the selected theme texture or built-in fallback, resolves the corresponding hotspot, binds the texture and draws it with output-local scale/transform/clipping. Relative libinput motion is constrained to enabled output bounds, sent through Smithay pointer motion/frame, and requests fresh output frames. Pending output frames are consumed by the DRM renderer using either direct OpenGL ES scanout or the OpenGL ES-rendered GBM/CPU-upload compatibility route, with KMS completion events retiring the submitted resources.

The fallback path is verified in source to reach the actual texture binding and draw pass, rather than merely being inserted into a cache. Client-provided Wayland cursor surfaces remain on their separate SHM surface path and use their committed hotspot.

**Scheduling caveat:** the initial three-second warm-up polls for asynchronous Xcursor completion at frame cadence, but it is not a worker-completion signal. If loading exceeds the window while the pointer remains idle, the fallback stays visible until another event requests a frame. A future worker-to-event-loop wakeup is preferable to an unbounded high-frequency polling period.

This audit is source inspection only. It does not establish successful compilation, live OpenGL ES rendering, KMS presentation, cursor movement on physical hardware, or multi-monitor behavior. No build or tests were run.


### Native cursor completion and redraw scheduling

The DRM event loop keeps output frames flowing while the native cursor texture owner reports pending work. Pending work includes queued/in-flight Xcursor decoding and OpenGL ES upload fences that have not completed. This status is surfaced through the per-GPU surface pipeline cache and OpenGL ES backend, so the scheduling policy is shared by direct and CPU-upload compatibility presentation. The loop requests frames at the existing 16 ms animation cadence only while this work remains; once the themed asset is promoted to the ready cache, normal idle dispatch resumes. The built-in fallback arrow remains drawable during the transition.


## Desktop item artwork preparation (2026-11-26)

The OpenGL ES surface pipeline cache now exposes preparation of canonical desktop-item artwork. It resolves the approved asset variant using theme, Trash contents and effective output scale; loads and validates the RGBA8 payload under the configured Human Interfaces root; retains the decoded snapshot by texture key; and queues it in the existing desktop icon texture cache. Unsupported item kinds return no asset. This does not yet render the icon: per-output geometry, descriptor binding and draw submission in `surface_compositor`, plus selected-item highlighting, remain follow-up work. No build/tests were run.


### Renderer-independent wallpaper decode ownership — 30 November 2026

The compositor now owns a `WallpaperRuntime` outside the OpenGL ES pipeline cache. It polls the bounded image decoder without blocking, retains the ready RGBA8 buffer in an `Arc`, and attaches that immutable CPU pixel buffer to the per-frame `WallpaperSnapshot`. The runtime has no graphics API dependency, so each future GLES renderer can upload the same immutable pixels into its own context-local texture cache.

This is a CPU data-ownership milestone only. The Smithay GLES output adapter does not yet consume the snapshot pixels, create a texture, or draw a wallpaper element. Decode completion also does not yet have a dedicated event-loop redraw notification; if decoding completes after the current frame, another frame request may be needed before the ready pixels are observed. The next step is the per-renderer GLES texture cache and ordered wallpaper render element, together with completion-driven redraw scheduling. No build or tests were run for this change.


### Smithay GLES wallpaper texture adapter — 30 November 2026

A feature-gated GLES adapter now imports decoded RGBA8 wallpaper pixels into a Smithay `TextureBuffer<GlesTexture>` using `Fourcc::Abgr8888`, the Smithay 0.7 memory format that maps to GL RGBA/UNSIGNED_BYTE. A per-renderer cache hashes dimensions and pixel content to avoid repeat uploads. The adapter can create a `TextureRenderElement` from the existing output-local wallpaper layout/UV geometry, preserving Fill, Fit, Stretch and Center.

This is not yet part of the active frame: `SmithayDrmOutput` still renders Wayland surface elements only, and the server dispatcher still uses OpenGL ES. The next step is to transfer native DRM surface ownership to the Smithay output lifecycle, connect GLES presentation to the live dispatcher and validate output transform/scale correctness. No build or tests were run.


### Smithay GLES wallpaper output element — 30 November 2026

The native `SmithayDrmOutput` adapter now owns a per-output/per-renderer `GlesWallpaperTextureCache`. When a frame snapshot contains decoded wallpaper pixels, it imports or reuses the static texture and inserts its `TextureRenderElement` before the Wayland surface-tree elements. The element dimensions come from the active DRM mode; the initial output policy is Fill. The desktop fallback color remains the clear color while a wallpaper is absent or still decoding.

This is a source-level integration into the Smithay output adapter, not proof of live display: `server/rendering.rs` still dispatches through the legacy OpenGL ES backends, and the Smithay output adapter is not yet the active presenter. Native cursor and context-menu artwork are also not yet part of the GLES element list. No build, formatting, tests, CI, ISO or physical-display validation was run.


### Smithay GLES native mode rollback — 30 November 2026

The active Smithay output adapter now treats a logical-to-native mode change as staged state. Before changing the Smithay surface timing it retains the previous native DRM mode, rejects another change while a frame or prior mode transaction is outstanding, and resets the swapchain for the new dimensions. If GLES rendering, primary-plane fence waiting, or KMS frame submission fails before Smithay accepts the frame, AureaOS attempts to restore the previous timing and resets the swapchain again. A rollback failure is preserved in the returned error rather than hidden.

The previous mode is retained after successful queueing and cleared only when Smithay confirms completion of the corresponding frame at VBlank. A VBlank that does not confirm completion does not release the pending-frame guard or authorize rollback. This avoids treating an event alone as proof that KMS has released the submitted buffer.

This is source-level transaction handling only. Atomic KMS behavior, failure injection, build/test results, hotplug and VT transitions, and physical monitor modesets still require runtime verification. The retired OpenGL ES renderer tree is no longer registered or part of the active source path; remaining work is grouped verification and physical presentation validation.


### Smithay scanout shutdown ordering — 30 November 2026

The normal Wayland server shutdown path now mirrors the safe libseat pause ordering: it first disables every Smithay-managed KMS output, retains all presenter and graphics resources if any disable fails, and only after successful disable drops the Smithay presenter registry. Legacy KMS surfaces are then cleared; shared GBM and renderer resources are released only if that second stage also succeeds. This closes a lifecycle gap where the pause path was safe but normal event-loop shutdown could previously release GBM dependencies without first disabling Smithay-owned scanout.

Source inspection only; no runtime KMS teardown, fault-injection, compile or test result is claimed.


### GLES presenter recreation after libseat resume — 30 November 2026

The resume path now restores native DRM/KMS surfaces and immediately reconciles/publishes each existing device's outputs. Output reconciliation constructs the Smithay GLES presenter for each output, so the compositor does not resume with only the legacy surface manager after the pause path has correctly released the old Smithay presenters. If either KMS surface restoration or GLES presenter construction fails, the affected device's stale output globals are withdrawn rather than left advertised without a working presentation path.

This closes a lifecycle gap found by tracing the actual startup, hotplug, pause and resume call graph. It remains source-level verification; runtime VT switching and hardware presentation still need testing.


### Smithay GLES context-menu overlay — 30 November 2026

The active Smithay GLES output adapter now consumes the same immutable
`DesktopContextMenuLayout` and Light/Dark asset descriptor as the OpenGL ES
composition path. It loads the validated RGBA8 artwork once per presenter,
uploads it to the renderer-local desktop artwork cache, and inserts the
texture element above application surfaces and below the native pointer.
Geometry is converted from global logical coordinates to output-local
physical coordinates using the existing integer/fractional scale and output
transform helpers. Source tests cover 1x, 2x and secondary-monitor placement.

The overlay remains non-fatal when the generated context-menu RGBA payload is
missing. Its four menu commands remain semantic intents; this rendering change
does not implement command dispatch. No build, test, rustfmt or physical visual
validation has been run for this change.


### GLES desktop-item selection treatment — 30 November 2026

The earlier OpenGL ES-only status above is superseded for the Smithay GLES output
adapter. Per-output desktop item geometry now drives both the selected Trash
artwork and a renderer-local 64×64 premultiplied-alpha blue outline. The
outline is generated from bounded CPU pixel data, uploaded through the same
GLES desktop-artwork cache, and layered immediately behind the icon. It is
only emitted for the selected item in the immutable frame snapshot. This is
source integration; visible alpha blending, z-order and interaction still
require grouped runtime and physical-display validation.


## 30 November 2026 — Current GLES source-state correction

The status above supersedes older paragraphs in this document that describe the live dispatcher as OpenGL ES or state that the GLES adapter is inactive. On the current `main` branch, `server/rendering.rs` dispatches pending output frames to `SmithayDrmOutput`; the matching Smithay GLES renderer is selected per DRM node, and VBlank events are first delivered to the Smithay presenter registry. The adapter contains GLES elements for decoded wallpaper, mapped Wayland surfaces, native context menu, desktop selection outline and native cursor.

The repository still contains a substantial unregistered `src/OpenGL ES/` implementation tree and historical tests/docs. Those files are not proof of an active OpenGL ES runtime and must not be reconnected. The legacy CPU/GBM KMS path and `ManagedDrmSurface` transaction/recovery logic are separate concerns: retain them until their remaining KMS, rollback, hotplug and session responsibilities are either transferred to Smithay or deliberately removed with safe failure handling.

No build, formatting, test, CI, ISO or physical-display validation was performed for this documentation correction.

## Per-workspace wallpaper ownership — 2 December 2026

The four virtual workspaces now each own an independent compositor-side wallpaper manager. All four start with the same embedded AureaOS wallpaper and Fill policy. The initial user wallpaper preference is seeded into all four workspaces so startup remains visually consistent; later wallpaper changes can target one workspace without mutating the others.

Workspace switching updates both the window manager's active workspace and the desktop appearance manager before requesting the next output frame. The existing asynchronous wallpaper decoder follows the selected workspace's asset identity and refreshes the corresponding decoded pixels without blocking the render path.

The desktop startup now loads four independent wallpaper preference records from `~/.config/aureaos/wallpaper.conf` and passes each asset and fit policy through the desktop factory into its matching compositor workspace. Existing legacy `path=` / `mode=` configuration is read compatibly and applied to all four workspaces, preserving the previous global wallpaper on upgrade. The versioned-by-key workspace format uses `workspace.N.path` and `workspace.N.mode`; writes are atomic and retain mode 0600. A store API can persist all four records. The user-facing selector and Settings controls are still pending. Desktop item collections and selections are now isolated per workspace, while the system Trash visual state is propagated to every workspace. Each workspace can therefore retain its own desktop entries, positions and selected item. Persistence and user-facing controls remain future work in the relevant Settings sections.

## Per-workspace desktop items and workspace OSD — 2 December 2026

`AureaCompositor` now owns one `DesktopItemsManager` and one selection slot per virtual workspace. Desktop hit testing and render snapshots resolve against the active workspace. On a workspace switch, the compositor restores that workspace's selection and publishes it to the shell projection. Trash remains a system item in every workspace; its service-provided visual state is broadcast to all four models.

A successful workspace switch also starts a 2.5-second OSD. The current Smithay GLES artwork path draws the one-based workspace number in white, using a large seven-segment glyph on a subtle dark plate at the upper-left of each output. The OSD is part of the immutable frame scene, remains above desktop panels and below the native pointer, and keeps frames scheduled until it expires. A 200 ms workspace transition uses smoothstep easing and the direction of travel to slide the incoming scene from just beyond the corresponding output edge to its resting position. Mapped toplevels and their popups, the active wallpaper, and desktop icons/selection artwork share the same physical horizontal offset; the native pointer and workspace-number OSD remain anchored. The low-alpha, premultiplied neutral-blue light sweep remains as a restrained interactive-accent cue below the OSD and pointer. The event loop maintains the existing 16 ms animation cadence only while the short transition is active. This is a real incoming-scene translation, but it does not yet retain and slide the outgoing scene in parallel: the newly exposed edge is filled by the desktop clear color rather than a captured previous workspace frame. The effect therefore remains a lightweight single-scene transition, not a full dual-scene cross-slide.

Per-workspace desktop item and selection state is currently in memory only. There is no Settings UI or persistence for these models yet. The OSD and transition source integration have not yet been formatting-checked, built, tested, exercised in CI or validated on a physical display. The compositor and Wayland server also expose a live per-workspace wallpaper update path; changing one workspace requests fresh output frames and leaves the other three wallpaper managers untouched.

## AureaOS-owned UI text rasterization — 4 December 2026

The compositor now has a dedicated render::text module using the pinned pure-Rust fontdue rasterizer. It reads the Noto Sans variable font installed from aurea-human-interfaces/fonts/source at /usr/share/fonts/aureaos/noto-sans/NotoSans-Variable.ttf and rasterizes bounded left-to-right text runs into compositor-owned RGBA artwork. The first consumer is the native panel artwork: Overview, App Exposé, System Settings and Power Confirmation now draw actual glyphs rather than relying exclusively on decorative bars.

This is an initial glyph rasterizer, not a complete typography engine. It does not yet provide shaping, bidirectional layout, script fallback, emoji rendering, variable-axis selection, text wrapping or a reusable shared UI text-layout API. The Power Confirmation wording is currently static artwork; it is not yet bound to the pending Power Manager action or localized runtime state. The new path has not yet been confirmed by the current grouped CI run or by a booted ISO on physical hardware.
