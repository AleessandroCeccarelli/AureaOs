<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Platform

This directory contains AureaOS components that implement the native desktop platform boundary.

## Current workspace crates

- **`aurea-compositor`** — native Wayland compositor built on Smithay. It owns AureaOS compositor policy, surface lifecycle, scene composition, input integration, and the GLES2/EGL presentation adapter.

## Ownership rules

- Keep the compositor as an independent crate. Do not turn this directory into a single platform mega-crate.
- Keep shared, technology-neutral contracts in `Aurea-APIs/`; platform-specific Smithay, DRM/KMS, GBM, libinput, Udev, and libseat integration belongs in the relevant platform adapter.
- Fedora, Mesa, Smithay, and established Linux services remain responsible for their upstream infrastructure. AureaOS should add only the integration and product policy it owns.
- The desktop composition root remains in `components/aurea-desktop`; session lifecycle and desktop interaction coordination remain in `Aurea-Shell/`.
- Add another crate here only when it has a distinct responsibility and a clear dependency boundary.

The directory name describes an ownership boundary, not a promise that every low-level Linux service is reimplemented by AureaOS.
