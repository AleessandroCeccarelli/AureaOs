<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Dependency Register

## Scope and status

This register records the current architectural dependency boundaries visible in the repository manifests. It is not a resolved dependency graph and does not claim that packages have been built, linked, installed or runtime-verified.

Fedora Linux 45, x86_64, remains the target platform for AureaOS Roma 1.0. Fedora supplies the Linux kernel, drivers, firmware, Mesa and established system infrastructure. AureaOS owns its Rust services, desktop behavior, APIs, shell and compositor.

## Current compositor boundary

The crate `Aurea-Platform/aurea-compositor` currently has no implementation dependencies. It is an empty architectural boundary and does not provide a running Wayland compositor.

The root `Cargo.lock` is absent. Consequently, this repository snapshot does not provide evidence of the fully resolved direct and transitive Cargo dependency graph. Transitive dependency closure must be re-established only during the later, authorized verification phase.

## Direct platform dependencies visible in manifests

| Domain | Current manifest-level dependencies | Ownership boundary |
|---|---|---|
| Wayland server | `wayland-server`, `wayland-protocols`, `calloop` in `aurea-wayland` | AureaOS Wayland service owns protocol/resource lifecycle. |
| Wayland client | `wayland-client`, `wayland-protocols-misc` in Shell and `wayland-client` in the shared clipboard adapter | Application and Shell client integration. |
| Session | `libseat`, `calloop`, `rustix` in `aurea-session` | Aurea Session owns seat/device access and lifecycle. |
| Input Linux adapter | Rust crate `input` with `udev`, `libinput_1_19` features; `udev`, `calloop`, `libc` | Linux event ingestion and translation belong to `aurea-input-linux`; hardware-neutral policy belongs to `aurea-input`. |
| KMS | `drm`, `gbm`, `calloop` in `aurea-kms` | Aurea KMS owns output submission and presentation lifecycle. |
| Compositor | No dependencies in the current empty manifest | To be reconstructed only after service inventory and contracts. |

The Rust package named `input` is the libinput binding used by the Linux input adapter. It is not a compositor framework and must not be confused with one.

## Dependency policy

- Keep AureaOS services in Rust; do not introduce C++ into the workspace or add language bridges.
- Prefer public Wayland protocols and maintained Linux interfaces at narrow adapter boundaries.
- Keep platform-specific types out of shared, technology-neutral APIs.
- Do not duplicate kernel, driver, libinput, udev, libseat, DRM/KMS, GBM, EGL or Mesa infrastructure; AureaOS owns policy, integration and lifecycle.
- Do not add X11 or Xwayland.
- Do not add an external compositor framework or reproduce one as an internal framework.
- Keep Fedora official repositories as the approved base-image package source unless a separate product decision changes this policy.
- Record exact package versions and the resolved Cargo graph only after the authorized verification phase.

## Verification limits

No dependency resolution, build, test, CI, ISO build or hardware validation is claimed by this document. The absence of the root lockfile means that transitive dependencies cannot be certified from the current repository snapshot alone.
