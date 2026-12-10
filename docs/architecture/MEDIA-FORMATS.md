<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Official Media Format Registry

- Status: **Official product policy**
- Version: 1.0
- Date: 2026-11-29
- Primary language: English
- Italian companion: [MEDIA-FORMATS-it.md](MEDIA-FORMATS-it.md)
- Scope: formats accepted by AureaOS applications and system services. This registry is authoritative; implementation status is tracked separately.

## 1. Policy

AureaOS supports a deliberately selected set of media formats. A format is not supported merely because a third-party library can decode it. New formats require an explicit product decision, an implementation compatible with Fedora Linux 45, licensing and dependency review, resource limits, tests, and an update to both language versions of this registry.

The wallpaper system accepts **still raster images only**. Animated images and video files are not desktop wallpaper formats.

File extensions are hints for file pickers, not a security boundary. Importers must inspect file signatures/container metadata, validate decoded content, enforce dimension and memory limits, and reject malformed or unsupported input.

## 2. Official desktop wallpaper image formats

The following formats are approved for the AureaOS wallpaper format policy. “Approved” describes the product decision; it does not claim that every decoder has already been integrated or verified on Fedora Linux 45.

| Format | Accepted extensions | Intended use | Implementation status |
|---|---|---|---|
| JPEG | `.jpg`, `.jpeg`, `.jpe` | Photographs and general-purpose images | Existing TurboJPEG path; local validation pending |
| PNG | `.png` | Lossless images, transparency and digital artwork | Decoder source present; build/test verification pending |
| BMP | `.bmp` | Bitmap compatibility and legacy images | Decoder source present; build/test verification pending |
| TIFF | `.tif`, `.tiff` | Professional photography, scans, publishing and archival images | Decoder source present; build/test verification pending |
| WebP (static) | `.webp` | Efficient web and general-purpose still images | Decoder source present; build/test verification pending |
| HEIC / HEIF (HEVC still image) | `.heif`, `.heic` | Modern camera and smartphone photographs | Deferred: no approved HEVC still-image decoder is available in the official Fedora 45 repositories |
| AVIF (still image) | `.avif` | Efficient modern still images | AVIF-only libheif adapter selected; Fedora package integration pending |


### Image handling rules

- JPEG, PNG, BMP, TIFF, WebP and AVIF are the approved wallpaper image-format list for this policy version. HEIC/HEIF remains deferred.
- GIF is **not accepted**, including as a first-frame still image.
- APNG and animated WebP are rejected. The importer must not silently turn an animated asset into a wallpaper by selecting a frame.
- TIFF is a still-image format. If a TIFF container has multiple pages/images, the wallpaper importer uses the first page only. It does not play or cycle through pages.
- AVIF support means still-image decoding only. It does not authorize AV1 video playback. HEIC/HEIF remains unsupported until an approved HEVC decoder is available.
- Decoded wallpaper pixels are normalized to the compositor's validated RGBA8 input contract. High-bit-depth or HDR source preservation and color-managed HDR output are not implied by this initial wallpaper policy.
- Extensions alone never establish support. Content signatures and decoder capability must agree.

## 3. Explicitly not supported for desktop wallpapers

The following formats are outside the approved wallpaper list for version 1.0:

| Format / type | Decision |
|---|---|
| DIB as a standalone `.dib` file | Not approved in v1.0; only BMP files with the `.bmp` extension are accepted |
| GIF | Rejected |
| APNG | Rejected |
| Animated WebP | Rejected |
| Video containers and codecs (including MP4, MOV, MKV, H.264, HEVC and AV1 video) | Rejected |
| SVG | Not accepted as a wallpaper input; vector rendering is a separate product decision |
| PDF | Not accepted as a wallpaper input; document rasterization is a separate product decision |
| Camera RAW formats | Not accepted in the initial wallpaper scope |
| JPEG 2000 | Not approved |
| HEIC / HEIF still images requiring HEVC decoding | Deferred; no approved HEVC decoder is available in the official Fedora 45 repositories |
| OpenEXR | Not approved in the initial wallpaper scope |

This list is intentionally closed. Do not add fallback decoders or silently accept additional formats without a registry decision.

## 4. Stickers and animated UI assets

Stickers are approved as transparent image assets for chat, notifications and other application-owned UI surfaces. This approval is separate from the desktop wallpaper policy above: GIF, APNG and animated WebP remain rejected as wallpapers.

| Sticker asset | Accepted formats | Behavior |
|---|---|---|
| Static sticker | PNG, static WebP | Preserve alpha; render at intrinsic aspect ratio and fit within the receiving UI slot |
| Animated sticker | GIF, APNG, animated WebP | Preserve alpha, frame timing and loop metadata; decode on the bounded media worker |
| Vector/video sticker containers (including TGS/Lottie and WebM) | Deferred | Require separate renderer/codec, resource and licensing decisions |

The `aurea_media::decode_sticker` API provides bounded decoding for static PNG and WebP stickers, preserves RGBA alpha, and explicitly rejects APNG and animated WebP rather than silently importing their first frame. GIF is not accepted by the static path and must use the dedicated animation decoder. `DecodeWorker::try_submit_sticker` submits this work to the existing single-threaded, bounded image queue, keeping codec work off the UI/render thread without creating a separate worker per sticker. Integration into application surfaces and visible sticker presentation remain outstanding. Sticker importers must inspect content signatures rather than trusting filename extensions. Animated assets use the shared animation limits: maximum 120 frames, validated dimensions/pixel count, bounded aggregate decoded bytes and a bounded decode queue. A rejected or unsupported asset must produce a visible fallback rather than blocking the UI. Stickers do not autoplay when outside the visible UI region; playback is driven only while the owning surface is visible.

## 5. Audio and music formats

**No audio or music codec/container has been approved by this registry yet.**

This section is reserved for future product decisions covering, at minimum:
- music playback formats and containers;
- lossless and lossy audio codecs;
- metadata and cover-art handling;
- recording, streaming and system-sound requirements, if approved separately.

Do not infer audio support from the presence of a library, Linux system package, or another application's capability. Audio formats must be added here only after an explicit decision and compatibility/licensing review for Fedora Linux 45.

## 6. Other media categories

Additional categories (for example video playback, capture, streaming, subtitles, and professional media interchange) are **not approved by this document**. They require separate scope and architecture decisions before any codec or container is added.

## 7. Dependency and implementation requirements

- Fedora Linux 45 is the compatibility baseline. Fedora is the development and validation environment, not the product dependency authority.
- Keep codec-specific implementations inside `aurea-media` or another explicitly designated media component. The compositor consumes validated pixel buffers and must not own image codec dependencies.
- Prefer narrowly enabled decoder features. Do not install broad codec/plugin bundles or encoders when only decoding is required.
- Review upstream and transitive licenses, Fedora package availability, runtime plugin discovery, security history, maintenance, footprint and ABI compatibility.
- Decode on bounded workers, never in a compositor frame/render callback.
- Apply input-size, dimension, pixel-count, allocation and output-byte limits. Reject malformed files and unsupported features deterministically.
- Record the exact decoder/library and package decisions in the relevant architecture document and development log.
- Update this English registry and its Italian companion in the same change whenever policy changes.

## 8. Change control

A new format may be added only when all of the following are recorded:
1. Product use case and exact extensions/container scope.
2. Static versus animated behavior, where applicable.
3. Fedora-compatible decoder/library and required runtime packages.
4. License and transitive dependency review.
5. Resource limits and malformed-input behavior.
6. Test coverage and verification status on Fedora Linux 45 and the supported development environment.
7. Matching updates to both registry language versions.

A codec being technically available is not, by itself, approval to ship it.
