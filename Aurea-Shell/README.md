<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Shell

This directory contains the native desktop Shell crate, `aurea-shell`.

## Responsibility

The Shell coordinates the user-facing desktop session: session lifecycle, shell surfaces and interaction flows, event coordination, and presentation of shared desktop capabilities through the documented AureaOS APIs.

## Boundary rules

- Keep session and shell interaction policy here.
- Use `Aurea-APIs/` for shared contracts and service interfaces.
- Use `components/aurea-human-interfaces` for native shared UI primitives and `Aurea-Design/` for their canonical visual resources.
- Treat compositor-owned window, output and input state as authoritative; do not create competing copies of compositor policy.
- Do not implement DRM/KMS, EGL, GBM, libinput or device/session managers in Shell. Those belong to the platform integration layer and upstream Linux/Smithay infrastructure.

Keep the Shell independent from the compositor's internal implementation wherever a shared contract is sufficient.
