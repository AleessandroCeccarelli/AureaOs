<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AVIF decoder decision and HEIC deferral

- Date: 2026-11-29
- Status: **AVIF selected for Fedora 45; HEIC/HEVC deferred**
- Owner: `components/aurea-media`
- Scope: single still-image wallpaper decoding only

## Product decision

AureaOS Roma 1.0 enables AVIF still-image decoding through libheif. HEIC/HEIF still images that require HEVC decoding are explicitly deferred because the official Fedora 45 repositories do not currently provide an approved HEVC decoder plugin for the selected libheif stack.

Do not add RPM Fusion, COPR or another third-party repository to the base image just to obtain HEVC support. Revisit HEIC only after a separate licensing, maintenance, security and reproducibility review approves a decoder source.

No image-sequence playback, video playback or media-player pipeline is included.

## Selected AVIF stack

- Rust wrapper: `libheif-rs 3.0.0`.
- Native runtime: Fedora 45 `libheif`.
- Build headers: Fedora 45 `libheif-devel`.
- Rust feature: the existing `aurea-media/heif` feature enables the libheif adapter, but the format detector accepts AVIF brands only.
- Fedora 45 libheif package metadata: version 1.23.7 in updates.
- Fedora's libheif runtime includes AV1 decoder modules (including dav1d/AOM variants) used by AVIF still images. This does not imply HEVC decoding availability.

Official package references:
- https://packages.fedoraproject.org/pkgs/libheif/libheif/fedora-45-updates.html
- https://packages.fedoraproject.org/pkgs/libheif/libheif-devel/fedora-45-updates.html

Upstream references:
- https://github.com/strukturag/libheif
- https://docs.rs/libheif-rs/3.0.0/libheif_rs/
- https://docs.rs/libheif-rs/3.0.0/libheif_rs/struct.SecurityLimits.html

## AVIF decoder requirements

1. Enforce compressed-input limits before passing bytes to libheif.
2. Create the context and apply security limits before parsing untrusted container data.
3. Bound image pixels using the configured maximum pixel count.
4. Bound total decoder memory and output bytes.
5. Reject AV1 image sequences and any container that does not expose exactly one top-level still image.
6. Validate dimensions, pixel count, per-axis limits and output length using checked arithmetic.
7. Decode to interleaved 8-bit RGBA. HDR source preservation is outside the initial wallpaper policy.
8. Validate plane presence, row stride and readable byte count. Copy row by row into a fallibly allocated packed RGBA8 vector.
9. Release native image, handle and context before returning the owned Rust buffer.

The format detector uses ISO-BMFF `ftyp` brands. Static `avif` is accepted; sequence brand `avis` is rejected even if it appears in the compatible-brand list. Generic `mif1` alone is not accepted. HEIC brands are rejected before codec invocation.

## HEIC / HEVC deferral

HEIC commonly stores HEVC-coded image data. Fedora's official free multimedia stack does not provide an approved HEVC decoder for this image profile. The product must not advertise HEIC support and then fail at runtime due to a missing plugin.

The Rust media format enum and wallpaper importer therefore accept AVIF only through the libheif adapter. HEIC/HEIF signatures are rejected as unsupported. Re-enabling HEIC requires all of:
- an approved decoder available from supported repositories;
- documented codec licensing and redistribution terms;
- Fedora package and update maintenance;
- security review of the native parser/decoder;
- positive tests on representative HEIC files and malformed inputs.

## Validation status

The Fedora package names are present in the KIWI profile. The Rust format detector accepts AVIF only and rejects HEIC. A Fedora KIWI Live image was built and the AureaOS desktop was observed running on the target Lenovo on 7–8 December 2026. However, the available record does not identify the image checksum/source commit or demonstrate AVIF decoding on that final image. AVIF must not be marked production-ready until the exact candidate image is identified and AVIF runtime tests pass.
