<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# HEIF / HEIC and AVIF decoder — Fedora integration decision

- Date: 2026-11-29
- Status: **Selected for the Fedora 45 image profile; native build and runtime validation pending**
- Owner: `components/aurea-media`
- Scope: single still-image wallpaper decoding only
- Italian companion: [HEIF-AVIF-DECODER-DECISION-it.md](HEIF-AVIF-DECODER-DECISION-it.md)

## Product boundary

AureaOS supports HEIF/HEIC and AVIF as still-image formats. The first implementation decodes only the primary still image. It does not enable sequence playback, video playback, or a media-player pipeline.

The adapter must:
- reject image sequences and multi-image containers;
- return owned, tightly packed RGBA8 pixels;
- run on the existing bounded media worker;
- keep native codec details out of the compositor and Vulkan renderer;
- apply input, pixel-count and output-memory limits before and during parsing/decoding.

## Selected technology

The selected decoder is **libheif**, accessed through **libheif-rs 3.0.0**.

Fedora Linux 45 package evidence:
- `libheif` is available in Fedora 45 updates at version 1.23.7-1.fc45.
- `libheif-devel` is available in the matching Fedora 45 updates repository.
- Fedora's libheif runtime package includes decoder plugin modules such as dav1d, AOM, JPEG and others under `/usr/lib64/libheif/`. The initial image does not need a separate plugin package for each decoder.
- The image profile includes `libheif` and `libheif-devel`; the desktop build enables the `heif` feature. The development package is removed from the final image after compilation; runtime libheif and its packaged decoder modules remain.

Official package evidence:
- https://packages.fedoraproject.org/pkgs/libheif/libheif/fedora-45-updates.html
- https://packages.fedoraproject.org/pkgs/libheif/libheif-devel/fedora-45-updates.html

Upstream and wrapper references:
- https://github.com/strukturag/libheif
- https://docs.rs/libheif-rs/3.0.0/libheif_rs/
- https://docs.rs/libheif-rs/3.0.0/libheif_rs/struct.SecurityLimits.html
- https://docs.rs/libheif-rs/3.0.0/libheif_rs/struct.HeifContext.html

## Decoder requirements

1. Enforce compressed-input limits before passing bytes to libheif.
2. Create the context and apply security limits before parsing untrusted container data.
3. Bound image pixels using `DecodeLimits.max_pixels()`.
4. Bound total decoder memory using `DecodeLimits.max_output_bytes()` or a stricter documented working-memory budget.
5. Parse from a borrowed buffer that remains alive for the context lifetime.
6. Reject `has_sequence()` and any container that does not expose exactly one top-level still image.
7. Validate dimensions, pixel count, per-axis limits and output byte length using checked arithmetic before decoding.
8. Decode to interleaved 8-bit RGBA. HDR source preservation is outside the initial wallpaper policy.
9. Validate plane presence, row stride and readable byte count. Copy row by row into a fallibly allocated packed RGBA8 vector; do not assume native stride equals width × 4.
10. Release native image, handle and context before returning the owned Rust buffer.

The wrapper feature set must include the API level that exposes the required security and sequence APIs (currently `v1_20`). Do not enable the wrapper's floating `latest` feature implicitly; select the minimum required API deliberately.

## Container identification

Use ISO-BMFF `ftyp` brands rather than filename extensions:
- Static AVIF brands include `avif`; reject sequence brand `avis`.
- Static HEIC brands include `heic` and `heix`; reject sequence brand `msf1`.
- A generic `mif1` brand alone is not proof of HEIC/AVIF support.
- Validate box lengths, integer overflow and compatible-brand alignment before reading fields.
- Signature detection selects a decoder only. libheif parsing, sequence rejection and decoded-output validation remain mandatory.

## Security and maintenance gate

libheif is a native parser for untrusted media and must be treated as a security-sensitive boundary. Before release, review current upstream advisories and release notes, keep the library patched through Fedora updates, retain resource limits and malformed-input tests, and consider a restricted helper process if the threat model requires process isolation.

## Validation status

The Fedora package names and versions have been checked against official Fedora 45 metadata and are recorded in the dependency register. The KIWI image profile now includes the runtime and development packages and enables the Rust feature. No Fedora KIWI build, decoder test against Fedora's libheif build, or runtime ISO test has yet been performed. Do not mark HEIF/AVIF production-ready until those checks pass.
