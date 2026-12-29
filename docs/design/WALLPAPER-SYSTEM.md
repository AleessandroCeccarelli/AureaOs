# AureaOS Wallpaper System

Status: architecture and initial implementation  
Date: 2026-11-29  
License: GPL-3.0-or-later

## Product goal

AureaOS provides a first-class **static-image wallpaper service** with selection, layout and per-monitor behavior expected from a modern desktop. The selected default artwork is `AureaOS-Roma-Desktop-3840x2160.jpg`, with `AureaOS-Roma-Clean-3840x2160.jpg` retained as its wordmark-free companion. The artwork selection is authoritative; runtime activation remains pending until the native wallpaper service is connected to the compositor rendering path. Wallpaper colors do not define the UI palette; shell, windows, panels and controls use the shared neutral Windows 11-inspired tokens.

This scope handles still raster images only. It does not include video wallpapers, animated-image playback, audio, GStreamer, FFmpeg playback pipelines, PipeWire media routing or a media-player subsystem. A future time-of-day wallpaper may switch between separate still images; it must not rely on continuous video playback.

The wallpaper service is independent from the OpenGL ES renderer. The renderer receives validated RGBA8 pixels and per-output placement data; it does not decode image formats.

## Fedora 45 still-image support

The authoritative format policy is maintained in [MEDIA-FORMATS.md](../architecture/MEDIA-FORMATS.md), with its Italian companion at [MEDIA-FORMATS-it.md](../architecture/MEDIA-FORMATS-it.md).

The currently accepted wallpaper formats are:

| Format | Extensions | Implementation |
|---|---|---|
| JPEG | `.jpg`, `.jpeg`, `.jpe` | TurboJPEG adapter |
| PNG | `.png` | Rust image backend |
| BMP | `.bmp` | Rust image backend |
| TIFF | `.tif`, `.tiff` | Rust image backend; first page only |
| WebP (static) | `.webp` | Rust image backend |
| AVIF (static) | `.avif` | libheif adapter; AVIF brands only |

HEIC/HEIF requiring HEVC decoding is deferred. The official Fedora 45 repositories do not provide an approved HEVC decoder for the selected base image. Do not add third-party repositories solely to enable HEIC. The format detector rejects HEIC/HEIF signatures.

GIF, APNG, animated WebP, video, PDF, SVG, camera RAW, JPEG 2000 and OpenEXR are not accepted wallpaper inputs under the current product policy. No animated format is silently converted to a still image.

Extensions are chooser hints only. The importer identifies formats from file signatures/container metadata and validates the actual decoded content.

## Layout modes

Per output, support Fill, Fit, Stretch, Center, Tile and Span.

- Fill: preserve aspect ratio and crop overflow.
- Fit: preserve aspect ratio and leave margins.
- Stretch: scale independently on each axis.
- Center: native pixel size, centered and clipped to the output.
- Tile: repeat a source image over the output.
- Span: place one desktop-wide composition across the selected output group.

Each output uses its own physical dimensions, scale and local coordinate space. Span must use the combined logical arrangement and account for gaps, mixed resolutions and output transforms.

## Static image collections

The service may later support a collection of still images that changes on a user-configured schedule, including a day/night sequence. Every item remains a normal still image decoded through the same bounded image pipeline. There is no animated-image playback, video decoding or audio.

The service should support per-monitor selection, a shared wallpaper across monitors and a single panoramic composition spanning a monitor group.

## Architecture boundaries

- `WallpaperManager`: selection, per-output assignment and fit mode.
- Still-image decoder modules: format-specific decode into `WallpaperPixels`.
- Optional still-image collection scheduler: changes the selected asset at configured intervals; it does not decode or play video.
- `WallpaperFrameCache`: bounded CPU/GPU image cache with explicit ownership and invalidation.
- OpenGL ES wallpaper renderer: uploads ready pixels and draws them below application surfaces and above the clear color.
- Power/session policy: pauses collection scheduling when the session is locked, suspended or in power-saving mode.

Do not bind the wallpaper cache to Wayland surface ObjectIds. Wallpaper assets have their own identity and lifecycle. Keep pending GPU resources alive until their submissions complete.

## Decoder and dependency policy

- Keep `aurea-media` as the sole public image-decoding API and keep codec-specific code behind private decoder adapters.
- Every supported decoder returns the same owned, tightly packed RGBA8 buffer with checked width, height, stride and exact byte length.
- Preserve explicit input, axis, pixel-count and output-memory limits. Enforce dimensions and allocation limits before pixel allocation; do not rely only on post-decode validation.
- Decode only on the bounded media worker, never on a compositor frame/render callback.
- Reject malformed/truncated files, unsupported bit depth/color spaces, oversized dimensions, excessive frame/page counts and allocation failures with stable service errors.
- HEIC/HEIF stays disabled until a decoder is approved for the Fedora base and its licensing/update/security obligations are reviewed.
- Do not introduce an X server, XWayland, OpenGL renderer, GNOME, KDE or Xfce dependency to implement wallpaper handling.

## Validation requirements

- Valid and malformed fixtures for each accepted format.
- Sequence and multi-page rejection behavior.
- Input, dimension, pixel-count and decoded-memory limits.
- Exact RGBA8 output length and stride handling.
- No decode work on the compositor render thread.
- Cache invalidation and resource lifetime tests.
- QEMU and physical GPU validation of the wallpaper upload path after the Live image boots.
