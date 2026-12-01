# Aurea Media Service — architecture and Fedora 45 integration

- SPDX-License-Identifier: GPL-3.0-or-later
- Last reviewed: 2026-11-29
- Status: in-process media service implemented; Fedora 45 KIWI build and final-image runtime verification pending.
- First production consumer: desktop wallpaper pipeline.

## Decision

AureaOS owns the media service, public API, validation policy, resource limits, scheduling, error model and desktop integration. Codec-specific decoding remains behind private adapters in the `aurea-media` crate.

The first phase is an in-process Rust library, not a standalone daemon or IPC protocol. A daemon would add lifecycle, protocol versioning, transport, permissions and recovery before multiple independent clients need it.

## Current format support

| Format | Backend | Fedora 45 packages |
|---|---|---|
| JPEG | TurboJPEG legacy C API behind Aurea-owned C shim and private Rust FFI | `turbojpeg`, `turbojpeg-devel` |
| PNG | Rust `image` crate | Pure Rust |
| BMP | Rust `image` crate | Pure Rust |
| TIFF | Rust `image` crate | Pure Rust; first page only |
| WebP (static) | Rust `image` crate | Pure Rust |
| AVIF (static) | `libheif-rs 3.0.0` through system libheif | `libheif`, `libheif-devel` |
| HEIC / HEIF requiring HEVC | Not enabled | Deferred; no approved HEVC decoder in official Fedora 45 repositories |

The Cargo feature named `heif` enables the libheif adapter, but the current format detector accepts AVIF brands only. HEIC/HEIF signatures are rejected before native codec invocation. Do not add third-party repositories solely to obtain HEVC decoding.

## Crate responsibilities

`aurea-media` owns:
- stable backend-independent Rust API;
- input and decoded-image limits;
- signature/container inspection and format dispatch;
- bounded decode-worker contract;
- owned, tightly packed RGBA8 output;
- stable errors and malformed-input tests;
- private codec adapters.

It does not own:
- OpenGL ES objects, GPU upload, texture lifetime or render scheduling;
- wallpaper fit/crop/layout policy;
- desktop scene composition;
- file selection or user preferences.

The compositor consumes the owned RGBA8 result and converts it into its local `WallpaperPixels` contract. `aurea-media` has no dependency on the compositor, Smithay or OpenGL ES.

## JPEG native boundary

The JPEG backend uses the legacy TurboJPEG C API from Fedora's system libjpeg-turbo package. A small Aurea-owned C shim isolates all TurboJPEG handles, constants and ABI details. Rust calls only the shim's exported functions; C-library ownership does not cross the FFI boundary.

Fedora 45 package names:
- Runtime: `turbojpeg`.
- Build: `turbojpeg-devel`.
- Fedora 45 package metadata: TurboJPEG 3.1.4.1-2.fc45; development package provides `pkgconfig(libturbojpeg)`.

References:
- https://packages.fedoraproject.org/pkgs/libjpeg-turbo/turbojpeg/fedora-45.html
- https://packages.fedoraproject.org/pkgs/libjpeg-turbo/turbojpeg-devel/fedora-45.html

The workflow `.github/workflows/turbojpeg-abi.yml` compiles a C ABI probe and decodes the committed wallpaper in a Fedora 45 container. This validates only the probe and tested JPEG asset; it does not replace Rust adapter tests or final ISO runtime verification.

## AVIF native boundary

The AVIF backend uses `libheif-rs 3.0.0` and Fedora 45's `libheif` 1.23.7 package. The image profile includes `libheif` and `libheif-devel`; the development package is removed after compilation and the runtime library remains.

The parser:
- accepts static `avif` brands;
- rejects sequence brand `avis`, including in compatible-brand lists;
- rejects generic `mif1` without an explicit AVIF brand;
- rejects HEIC/HEIF brands until an approved HEVC decoder is available.

AVIF decoding applies input, pixel-count and total-memory limits before native parsing, rejects sequences and multi-image containers, validates dimensions/stride/output length with checked arithmetic, and returns owned RGBA8 pixels.

References:
- https://packages.fedoraproject.org/pkgs/libheif/libheif/fedora-45-updates.html
- https://packages.fedoraproject.org/pkgs/libheif/libheif-devel/fedora-45-updates.html
- https://github.com/strukturag/libheif
- https://docs.rs/libheif-rs/3.0.0/libheif_rs/

## Decode contract

Input:
- borrowed compressed bytes;
- explicit source format identified from a validated signature/container;
- caller-selected limits, never implicit unbounded allocation.

Output:
- width and height;
- tightly packed RGBA8;
- exact byte length = width × height × 4, using checked arithmetic;
- no GPU handles and no borrowed C buffers.

Initial conservative limits:
- compressed input: 64 MiB;
- each image dimension: 16,384 pixels;
- decoded RGBA8: 256 MiB;
- a separate pixel-count limit and checked stride/length arithmetic before allocation.

Decode work runs on the bounded media worker, never on the compositor render thread.

## Fedora image integration

The KIWI image profile includes the native runtime and development packages required by the enabled formats. The Fedora root hook compiles the desktop with the locked Cargo dependency graph and the `heif` feature. Build-only headers and tools are removed after compilation; runtime codec libraries remain.

## Validation status

- Rust media API and decoder modules are present in the repository.
- Fedora 45 package selections are recorded in the dependency register.
- HEIC/HEVC is explicitly deferred.
- First Fedora KIWI build, final-image AVIF decode, JPEG adapter runtime verification and complete malformed-input test suite remain pending.
- Do not claim production readiness until the Fedora image build and runtime tests pass.
