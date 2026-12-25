<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS ISO Build Strategy

**Status:** image factory reference; desktop runtime packaging is blocked until the native compositor reconstruction is complete.

## Platform foundation

AureaOS Roma 1.0 targets Fedora Linux 45 on x86_64. Fedora supplies the kernel, firmware, drivers, Mesa and established system infrastructure. AureaOS supplies its own Rust desktop services, Shell, APIs and compositor.

## Current desktop limitation

The previous compositor implementation was removed on 25 December 2026. The current `aurea-compositor` crate is empty and does not provide a running Wayland compositor. Therefore this repository state must not be described as a complete graphical desktop image, and the ISO build workflow must not be treated as evidence of a usable desktop session.

The image strategy may continue to maintain the Fedora base, boot chain, package policy and asset staging. Do not claim that the desktop session can be launched until the compositor, service integration and session startup have been reconstructed.

## Technology boundaries

- Wayland is the desktop protocol; no X11 or Xwayland.
- AureaOS services are implemented in Rust. Do not add C++ or language bridges.
- Use maintained Linux interfaces such as libinput, udev, libseat, DRM/KMS, GBM, EGL and Mesa at narrow service boundaries.
- AureaOS owns its domain state, policy, lifecycle and APIs.
- Do not add an external compositor framework or reproduce one as an internal framework.
- Fedora official repositories remain the approved base-image package source unless an explicit product decision changes this policy.

## Build and verification policy

During the current architecture reconstruction, do not run builds, tests, CI, ISO creation or hardware campaigns. Once reconstruction is complete and explicitly authorized, record the exact source commit, Fedora package versions, toolchain, build artifact checksum and observed boot/runtime results.

A successful image build alone does not establish a working Wayland session or physical display pipeline. See the root [Roadmap](../../ROADMAP.md) and [Dependency Register](../../docs/development/DEPENDENCY-REGISTER.md).
