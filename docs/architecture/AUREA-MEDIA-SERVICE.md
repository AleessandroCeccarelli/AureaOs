# Aurea Media Service — initial architecture decision

- SPDX-License-Identifier: GPL-3.0-or-later
- Status: Proposed architecture; the legacy JPEG API passed the Fedora Linux 45 and Fedora container ABI/decode smoke tests. Local Fedora host verification and the remaining security/integration reviews are still pending.
- Scope: the first production consumer is the desktop wallpaper pipeline.

## Decision

AureaOS owns the media service, its public API, validation policy, resource limits, scheduling, error model, and integration with the desktop. It does not initially reimplement the JPEG entropy decoder, inverse DCT, chroma upsampling, and color conversion algorithms.

Use a small dedicated Rust workspace crate named `aurea-media` as an in-process service/library in the first phase. Do not create a standalone daemon or IPC protocol yet. A daemon would add process lifecycle, protocol versioning, transport, permissions, and failure recovery before there are multiple independent clients that need it.

The first JPEG backend is the legacy TurboJPEG C API from system libjpeg-turbo, called through a very small Aurea-owned C shim and private Rust FFI module. The compatibility probe has now compiled, linked and decoded the committed wallpaper in GitHub Actions containers for Fedora Linux 45 45 and Fedora. The tested packages were Fedora `libturbojpeg0` / `libturbojpeg0-dev` `1:2.1.5-4` and Fedora `libjpeg-turbo` / `turbojpeg` `3.1.4.1-2.fc45`. Both environments resolved `libturbojpeg.so.0` at runtime and produced identical 3840 × 2160 RGBA8 output. This proves the tested legacy API surface and runtime linkage in those container images; the user's Fedora workstation still needs its own local verification before the adapter is approved.

## Responsibilities

### `aurea-media` crate

Owns:
- a stable, backend-independent Rust API;
- input and decoded-image limits;
- format identification and dispatch;
- decode scheduling contract and cancellation/error propagation;
- conversion to an owned, tightly packed RGBA8 result;
- backend selection behind private modules;
- tests for malformed input, dimension overflow, limits, output length and format policy.

Does not own:
- Vulkan objects, GPU upload, texture lifetime or render scheduling;
- wallpaper fit/crop/layout policy;
- desktop scene composition;
- image file selection or user preferences.

### Proposed module boundaries

Keep each file narrowly scoped; split further if a file grows beyond the project's normal size budget.

- `lib.rs`: public exports only.
- `image.rs`: backend-independent decoded image type and pixel layout.
- `limits.rs`: input, dimension, pixel-count and output-memory limits.
- `error.rs`: stable service errors; do not leak C-library error strings as the public API.
- `decoder.rs`: decoder trait and dispatch contract.
- `jpeg/mod.rs`: private JPEG backend module boundary.
- `jpeg/turbojpeg.rs`: all TurboJPEG FFI and unsafe calls, no Vulkan or compositor imports.
- `service.rs`: request orchestration and worker-facing API, if needed; do not add a thread pool until an actual caller requires one.

The first implementation now exists as the `components/aurea-media` workspace crate. Its public API exposes `decode`, `ImageFormat`, `DecodeLimits`, `DecodedImage`, `PixelFormat`, and stable `DecodeError` values. The only implemented format is JPEG. The native boundary is a narrow C shim compiled against the system `turbojpeg.h`; Rust FFI calls only Aurea-owned shim functions. TurboJPEG handles, constants and codec ABI details stay in C. The compositor remains a consumer and must convert the returned owned RGBA8 buffer into its local `WallpaperPixels` contract. `aurea-media` has no dependency on the compositor, Smithay or Vulkan.

## Decode contract — first JPEG milestone

Input:
- borrowed compressed bytes;
- explicit source format or a validated JPEG signature;
- caller-selected limits, never implicit unbounded allocation.

Output:
- width and height;
- tightly packed RGBA8;
- exact byte length = width × height × 4, using checked arithmetic;
- no GPU handles, no borrowed C buffers, no C allocator ownership crossing the FFI boundary.

Initial JPEG policy:
- accept baseline and progressive JPEG;
- accept RGB, YCbCr and grayscale inputs;
- reject CMYK/YCCK until a deliberate color-management path exists;
- reject malformed, truncated, unsupported and over-limit images;
- enable the backend's progressive scan limit and fail on decoder warnings;
- never decode on the Vulkan/render thread.

Initial conservative limits:
- compressed input: 64 MiB;
- each image dimension: 16384 pixels;
- decoded RGBA8: 256 MiB;
- also enforce a pixel-count limit and checked stride/length arithmetic before allocation.
These are initial policy values, not universal constants; the API should make limits explicit and testable.

## Current implementation boundary

- The API is synchronous by design. Callers must invoke it from a bounded worker; no thread pool or cancellation framework is introduced until a real caller defines those requirements.
- Default limits are 64 MiB compressed input, 16,384 pixels per axis, 64 million pixels, and 256 MiB decoded RGBA8 output. Callers can provide stricter limits.
- Header inspection occurs before output allocation. Rust uses checked arithmetic and `try_reserve_exact`; the C shim rechecks dimensions and exact output length before writing.
- The C shim enables `TJFLAG_STOPONWARNING | TJFLAG_LIMITSCANS`, accepts RGB, YCbCr and grayscale, and rejects CMYK/YCCK.
- The header is inspected twice (pre-allocation and immediately before decode). This intentionally avoids retaining a native decoder handle across the allocation boundary.

## Security and process isolation

The C codec is a parser for untrusted binary data. Unsafe FFI must be contained in one private module and every pointer, length, return code, and handle lifetime must be checked.

For the built-in wallpaper milestone, an in-process library called from a bounded background worker is acceptable. Before exposing decoding to arbitrary files, downloads, previews, thumbnails, or third-party applications, reassess process isolation. If threat modelling requires it, move the decoder backend behind a small restricted helper process with a versioned local IPC protocol. Do not pay the daemon/IPC complexity cost before that need exists.

## Fedora/Fedora dependency policy

- Fedora is the development environment, not the dependency authority.
- Fedora Linux 45 45 is the target baseline.
- Fedora development headers are build-time only.
- The Fedora runtime package must be included in the eventual system package/image dependency graph.
- Do not vendor a second codec copy or silently bundle a static copy.
- Verify actual headers, exported legacy symbols, link name and runtime SONAME on both distributions.
- Review package security updates and license notices at release time; do not pin an old codec version indefinitely.

## Implementation gates

1. **Passed in CI containers:** compile and run `tools/dependencies/jpeg/turbojpeg-abi-probe.c` against the committed wallpaper on Fedora Linux 45 45 and Fedora. Both reported `TurboJPEG legacy API: OK`, 3840 × 2160, 33,177,600 RGBA8 bytes and opaque alpha.
2. **Passed in CI containers:** link and load `libturbojpeg.so.0` in both environments. Compilation and execution exercise the required legacy declarations and symbols, including the progressive scan-limit flag.
3. **Pending:** repeat the probe on the actual Fedora development workstation and record its installed package build; inspect and record the target runtime package inclusion in the Fedora image.
4. Review the probe and error paths before translating the minimal calls into Rust FFI.
5. Add the `aurea-media` crate and isolated backend only after gates 1–4 pass.
6. Unit-test the backend contract and run the workspace checks locally on Fedora, then verify the Fedora runtime package in the target environment.
7. Only then connect the returned pixels to the Vulkan wallpaper texture path.

## Explicit non-goals for this milestone

- writing a JPEG codec from scratch;
- building a general image editor or transcoder;
- introducing PNG, WebP, AVIF or SVG decoders before a real requirement;
- creating a permanent media daemon or IPC protocol now;
- adding GPU code to the media crate;
- modifying the existing wallpaper renderer before decoded pixels are proven correct.


## Bounded decode worker

The crate now exposes an optional `DecodeWorker` for callers that need to keep synchronous decoding away from latency-sensitive threads.

- One worker thread processes requests sequentially.
- The waiting queue has capacity one; one request may be in flight and one may wait.
- Submission uses non-blocking `try_send`; a full queue is reported as back-pressure.
- Compressed input is checked against the caller's byte limit before enqueueing.
- Each accepted request returns a one-shot receiver for its decoded result.
- Dropping all worker handles closes the request channel; the worker exits after queued work is drained.
- The worker is backend-neutral and has no compositor, Smithay or Vulkan dependency.

The worker is infrastructure only at this stage. The compositor does not yet own or call it, and the decoded pixels are not yet connected to the Vulkan wallpaper upload cache. The next integration must define ownership and lifecycle outside the render callback, poll completed results without blocking, and discard stale results when the wallpaper selection/revision changes.


## Wallpaper decode service integration boundary

The compositor now depends on `aurea-media` and contains a wallpaper-specific `WallpaperDecodeService` in `desktop/wallpaper/decode_service.rs`. The service owns the bounded media worker, submits the selected asset's compressed bytes, polls results without blocking, validates the returned RGBA8 buffer through `WallpaperPixels`, and tags successful results with an asset ID and monotonically increasing revision. Selection changes invalidate pending and ready results; a queue-full submission can be retried by selecting the same asset again.

This service is not yet wired into `AureaCompositor::render_output` or `RenderScene`, and its decoded pixels are not yet submitted to `VulkanWallpaperTextureCache`. This separation is intentional: next we must add a narrow handoff from compositor-owned decode state to the frame scene, then let the Vulkan backend consume only completed, current-generation pixels. No decode, wait, or allocation should be added to the render callback.


## Vulkan wallpaper decode handoff

The Vulkan surface pipeline cache now owns a lazily created `WallpaperDecodeService`. During frame preparation, the selected `WallpaperAsset` is synchronized with that service, the worker is polled once without blocking, and a completed `DecodedWallpaper` transfers its `WallpaperPixels` buffer into `VulkanWallpaperTextureCache` without cloning the pixel allocation. The cache uploads the pixels asynchronously and exposes the texture only after its fence completes and only while the matching asset/revision remains selected. Queue saturation is treated as transient and retried on a later frame. Clearing the selection invalidates decode state and clears the selected texture.

The decode worker performs JPEG work off-thread. Vulkan image allocation and upload submission remain on the backend's resource-preparation path; GPU completion is polled rather than waited on by the CPU frame path.
## Wallpaper decoder integration — 2026-11-24

The compositor now owns one WallpaperDecodeService alongside its persistent Vulkan surface pipeline cache. The bounded media worker is created during cache initialization, not lazily from the frame-composition callback. Frame composition only submits/retries a bounded request, polls its one-shot receiver without waiting, and hands completed RGBA8 pixels to the bounded Vulkan upload cache.

The decode service records the current asset/revision as failed when decoding, pixel validation, or worker delivery fails. Re-selecting the same asset does not submit the same failing request on every frame; selecting a different asset clears the failure state and starts a new revision. Queue saturation remains transient and is retried on a later frame.

The renderer still performs GPU upload asynchronously and only exposes the texture after its fence completes and its asset/revision matches the active selection. Local Fedora visual verification remains pending; CI compilation/tests must be run after the current grouped implementation work is complete.

## Wallpaper upload ownership and failure handling — 2026-11-24

The decode service retains its completed `DecodedWallpaper` while Vulkan prepares the texture upload. `VulkanWallpaperTexture::submit_pixels` now borrows the validated pixel buffer and copies it into the staging allocation; it does not consume the CPU buffer before command setup and queue submission have succeeded. The pipeline calls `take_ready` only after the texture cache confirms that the upload was accepted.

If texture allocation, staging setup, command setup, or queue submission fails, the decoded pixels remain owned by the decode service. The texture cache records the failed asset/revision and does not retry the same failed upload on every frame. A different wallpaper revision clears that per-selection failure latch. Clearing the wallpaper also clears the latch. This is a bounded failure policy, not an automatic recovery mechanism: retrying the same selection after a transient resource failure still needs an explicit retry policy.

The retained CPU buffer remains subject to the existing 256 MiB decoded-image limit. Staging still performs the expected transfer copy; no second full RGBA clone is introduced.


## Wallpaper selection invalidation — 2026-11-24

The Vulkan wallpaper cache now invalidates the previously visible texture as soon as a different asset/revision key is selected, before any fallible image allocation or queue submission. This prevents an older ready texture from remaining eligible when preparation of the replacement fails. Already submitted uploads are not destroyed or cancelled: they remain fence-backed and owned by the cache until completion can be established, then are discarded if their key is no longer selected. Clearing the wallpaper similarly removes visibility immediately while preserving pending-upload lifetime safety.


## Fatal Vulkan device loss handling — 2026-11-24

Wallpaper fence polling now preserves `ERROR_DEVICE_LOST` as a typed surface-composition error instead of flattening it into a generic texture string. The DRM scanout error carries an explicit device-loss flag to the server rendering dispatcher.

When the direct Vulkan render path reports device loss, the dispatcher stops the output/session rendering path instead of attempting the CPU compatibility fallback. That fallback shares the same logical Vulkan device and cannot recover a lost device. The scanout renderer also skips framebuffer cancellation, reacquisition, and retirement when device completion is uncertain; those operations could issue further Vulkan work or release resources still referenced by the GPU.

This is a fail-stop policy, not device recreation. Recreating the Vulkan backend requires a higher-level lifecycle that rebuilds the device, dependent caches, frame pools, and output bindings. That lifecycle remains future work. No automatic retry is performed after `ERROR_DEVICE_LOST`.


### Vulkan submission error propagation follow-up — 2026-11-24

The fatal device-loss path now also covers wallpaper GPU-upload submission, not only fence polling. The wallpaper texture cache latches `ERROR_DEVICE_LOST` as a synchronization failure and surfaces it as a typed cache error; the pipeline cache no longer flattens that failure into a string before frame composition handles it.

Frame composition and its clear/release/readback paths preserve the full `VulkanQueueSubmitError` classification. In particular, both the queue-submit result and the fence/device-idle completion results are inspected, so a device-loss reported by the fallback idle wait is not hidden by an earlier wait error. The scanout path therefore receives the fatal status and avoids unsafe framebuffer retirement or CPU fallback.

This still does not recreate the Vulkan device. It makes the current behavior consistently fail-stop when device loss is detected along these covered submission and wallpaper synchronization paths.


### SHM texture submission error propagation — 2026-11-24

The follow-up audit found that Wayland SHM texture cache errors could still be converted into generic texture strings in the surface compositor. The cache wraps queue submission and fence-completion failures as `VulkanShmTextureError::Command`; the composition layer now recognizes `ERROR_DEVICE_LOST` and preserves it as `VulkanSurfaceCompositionError::DeviceLost` for both preparation and completion paths. The empty-scene readback path also now uses the typed queue-submission error contract instead of the removed result converter.

A focused unit test was added for fatal device loss from the SHM texture cache. No build, formatting, tests or CI were run for this grouped change; local Fedora verification remains pending. This does not change the fail-stop policy or implement device recreation.


### Native cursor texture error propagation — 2026-11-24

Native cursor texture initialization now retains the typed `VulkanShmTextureError` through the surface pipeline cache. The composition layer classifies `ERROR_DEVICE_LOST` as fatal rather than flattening it into a generic texture message. A focused unit test covers this conversion. The first-time cursor upload still uses the synchronous convenience path; replacing it with a fence-polled asynchronous upload remains a separate performance/lifecycle task. No build, formatting, tests or CI were run for this follow-up.


### Legacy Vulkan result conversion follow-up — 2026-11-24

The compatibility conversion from `VulkanQueueSubmitError` to `vk::Result` now prioritizes `ERROR_DEVICE_LOST` whether it is reported by fence waiting or by the `device_wait_idle` fallback. This prevents older diagnostic/offscreen and frame-acquisition callers that still use `submit_and_wait()` from masking a fatal device-loss result. Two focused unit tests were added. No build, formatting, tests or CI were run.

The result conversion remains a `const fn`; fatal-result selection uses pattern matching rather than non-const equality operators. Follow-up commit: `2acb358a`.


### Native cursor upload is now asynchronous — 2026-11-24

The first native cursor texture no longer uses the synchronous `VulkanShmTexture::from_snapshot` convenience path. The surface pipeline cache submits the cursor snapshot with `submit_snapshots`, retains the fence-backed `VulkanPendingUpload`, and polls completion on subsequent frames. Until the fence signals, the compositor skips drawing the cursor rather than blocking the frame callback or sampling an incomplete image. Once complete, the cache publishes the texture with shared `Arc` ownership. Typed Vulkan errors, including fatal `ERROR_DEVICE_LOST`, continue through the surface-composition error path. No dependencies changed. No build, formatting, tests or CI were run; local Fedora verification remains pending.


## Desktop wallpaper image-format policy — 2026-11-24

The authoritative and closed format list is maintained in [`MEDIA-FORMATS.md`](MEDIA-FORMATS.md), with its Italian companion at [`MEDIA-FORMATS-it.md`](../it/FORMATS-MULTIMEDIALI.md). Keep implementation notes in this architecture document and product acceptance decisions in the registry.

The wallpaper importer is an image feature, not a video player. No video container, video codec, GStreamer or PipeWire dependency is part of this scope.

### Reference platforms

- Windows theme files document JPG/JPEG, BMP/DIB, TIFF/TIF, PNG and GIF wallpaper assets. Some newer managed desktop-background configuration interfaces deliberately document the narrower JPG/JPEG/PNG subset.
- macOS lets users select an image file, folder, photo set or Photos-library image as wallpaper. Apple's image platform documents JPEG, PNG, GIF, TIFF, HEIC and other formats; Preview also exports HEIC, JPEG, JPEG 2000, OpenEXR, PDF, PNG and TIFF.
- AureaOS adopts a practical still-raster subset for user-selected wallpapers rather than copying the narrowest policy interface of either platform. GIF is deliberately excluded even though the reference platforms may accept it.

### Accepted wallpaper formats

| Format | Extensions / container | Policy |
|---|---|---|
| JPEG | .jpg, .jpeg, .jpe | Required; existing backend retained during migration |
| PNG | .png | Required |
| BMP / DIB | .bmp, .dib | Required |
| GIF | .gif | Required; decode first frame only |
| TIFF | .tif, .tiff | Required; first image/page only |
| WebP | .webp | Required |
| HEIF / HEIC | .heif, .heic | Required; still-image decode, including HEVC-coded Apple photos |
| AVIF | .avif | Required |
| JPEG 2000 | .jp2, .j2k, .jpf, .jpx | Not approved in registry v1.0 |
| OpenEXR | .exr | Not approved in registry v1.0 |
| PDF / SVG / RAW | various | Not wallpaper inputs in the first release; these require rasterization, vector rendering or camera-RAW processing policies |

Format detection must inspect file content/signatures and validate the decoded container. Filename extensions are a chooser hint only, never the security boundary.

### Decoder architecture and output contract

- Keep aurea-media as the sole public image-decoding API and keep all codec-specific code behind private decoder adapters.
- Every supported decoder returns the same owned, tightly packed RGBA8 buffer with checked width, height, stride and exact byte length.
- Preserve the current input, axis, pixel-count and output-memory limits. Enforce dimensions and allocation limits before pixel allocation; do not rely only on post-decode validation.
- Decode only on the bounded media worker, never on a compositor frame/render callback.
- Reject malformed/truncated files, unsupported bit depth/color spaces, oversized dimensions, excessive frame/page counts and allocation failures with stable service errors.
- GIF is rejected as a wallpaper format. Multi-page TIFF is decoded as a still image using its first page; no page animation or video playback is implied.
- HEIC/HEIF support is image decoding through libheif with an HEVC still-image decoder plugin. This is not HEVC video playback.
- AVIF is a still-image format. Its decoder plugin/backend must be present and checked separately from HEIC's HEVC plugin.
- Do not add a codec dependency to the compositor. Native libraries belong to aurea-media; only decoded RGBA8 crosses the boundary.

### Native/user-selected wallpaper assets

The current compositor WallpaperAsset is a compile-time embedded JPEG with a static ID and byte slice. This is insufficient for arbitrary user-selected files. The next implementation must replace that restriction with an owned, validated asset descriptor (stable owned ID/path metadata and owned compressed bytes or a safely opened file handle), while keeping filesystem access out of the frame loop. The decode key must use owned identity and revision data so switching files invalidates stale results safely.

### Dependency decision gates

- Evaluate a narrowly featured Rust image crate adapter for PNG, BMP, TIFF and WebP, with only the necessary codec features enabled and decoder limits applied before allocation.
- Keep the existing TurboJPEG adapter until the replacement path is verified; avoid compiling two JPEG implementations indefinitely.
- Evaluate libheif for HEIC/HEIF and AVIF, including Fedora's separately packaged decoder plugins. HEVC image decoding requires the libde265 plugin; AV1 image decoding requires a suitable AV1 plugin such as dav1d or aomdec.
- Confirm exact Fedora Linux 45 package versions, runtime dependencies, upstream licenses and plugin availability before adding native packages to the target image. Do not install every libheif plugin or encoder.
- JPEG 2000 is not approved by the official media-format registry v1.0.
- No video playback, HEVC video, H.264, AV1 video, GStreamer or PipeWire work is authorized by this wallpaper-format decision.


## Implementation progress — common raster formats (2026-11-24)

The first decoder expansion is now present in source:

- ImageFormat includes JPEG, PNG, BMP, TIFF and WebP.
- JPEG remains routed to the existing TurboJPEG adapter.
- PNG, BMP, TIFF and WebP route through a private raster adapter backed by image 0.25.10.
- The dependency disables default features and enables only bmp, png, tiff and webp; no Rayon, video or unrelated image codecs are enabled.
- Raster decode applies maximum axis limits through the decoder API and validates pixel count, RGBA8 output bytes and exact output length before returning pixels.
- GIF is not exposed as a decode format. TIFF is a still-image format; multi-page input uses its first page.

Important verification boundary: this source has not been built or tested. image::Limits::max_alloc is documented as best-effort/non-strict for some decoders; axis limits are strict where supported. AureaOS therefore also validates output dimensions and bytes and retains a bounded decode worker. Do not describe this as a formally hard process-wide memory sandbox.

The Cargo manifest is updated, but Cargo.lock has not been regenerated. Before the next locked build, regenerate it on Fedora, inspect the resolved transitive license graph and confirm Fedora Linux 45 compatibility.

HEIC/HEIF and AVIF are not yet implemented. They remain the next decoder integration block; JPEG 2000 remains conditional.

## User-selected wallpaper assets — implementation progress (2026-11-24)

The compositor wallpaper source is no longer restricted to a compile-time JPEG byte slice:

- WallpaperAsset now owns its compressed bytes and identifier through shared immutable storage.
- from_bytes validates non-empty identity/input, enforces the configured compressed-input ceiling, and detects supported formats by file signature rather than extension.
- from_file reads a selected path into owned memory with a pre-read metadata size check and a bounded read. It is explicitly intended for a settings/media-I/O task, never a frame callback.
- Current asset signatures cover JPEG, PNG, BMP, TIFF and WebP; GIF signatures are rejected. HEIC/HEIF and AVIF are intentionally not accepted until their decoder adapters are present.
- Wallpaper manager/snapshot/decode keys now carry owned asset identity. Decode requests copy owned compressed bytes into the bounded media worker. The texture cache key is also owned, so arbitrary user-selected paths do not require static lifetimes.
- The renderer still only polls the worker and submits completed RGBA8 pixels; file reading and image decoding remain outside the frame/render callback.

This is an internal API change and has not been compiled. The user-facing file picker and settings persistence are separate work; this change provides the asset-loading boundary those features will call.


## Product clarification — GIF excluded from wallpapers (2026-11-24)

The Windows/macOS comparison above records formats documented by those platforms; it is not AureaOS's acceptance list. AureaOS deliberately does not accept GIF as a wallpaper, even as a first-frame still. The GIF decoder feature, `ImageFormat::Gif`, `WallpaperFormat::Gif`, signature detection, animated frame provider, and playback policy have been removed from the wallpaper/media implementation.

TIFF remains accepted as a still-image format for professional photography, scanning, publishing and archival workflows. TIFF may be lossless and support high bit depth; its files can be large. Multi-page TIFF is treated as a static image using its first page.
