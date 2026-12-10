<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS — Project Identity and Terminology

This document defines how AureaOS describes its product identity, source licensing, technical choices, and implementation status in public documentation.

## First-party, AureaOS-developed, and open source

AureaOS is developing its own desktop environment, shell, compositor integration, system APIs, services, and selected applications. These are **first-party** or **AureaOS-developed** components because their product direction, design, implementation, and maintenance belong to this project.

First-party does **not** mean closed-source. Original AureaOS work is licensed under GPL-3.0-or-later unless a file-level notice states otherwise. Third-party code, libraries, firmware, fonts, icons, and other assets retain their own licenses and attribution requirements.

For public communication, prefer:
- **AureaOS-developed desktop environment**
- **first-party AureaOS applications**
- **AureaOS-native system services and APIs**
- **independent desktop architecture**

Avoid calling the software *proprietary* when the intended meaning is that AureaOS owns and maintains its own implementation. In common software terminology, *proprietary software* usually implies restrictions associated with closed-source licensing and therefore creates an avoidable ambiguity.

The project may own its product names, visual identity, design decisions, and roadmap while keeping the source code open.

## Product philosophy

AureaOS is not intended to teach people how to use a computer again. It aims to preserve familiar, predictable workflows for users arriving from Windows, macOS, or another Linux desktop while providing its own coherent identity.

The priority is continuity, familiarity, integration, and dependable defaults—not novelty for its own sake. The desktop should work locally without requiring a cloud account. Online services and future account-based synchronization are optional extensions, not prerequisites for ordinary desktop use.

## Native desktop services and APIs

The long-term architecture is to expose desktop capabilities to applications through documented, versioned, permission-controlled interfaces. Applications should request narrowly scoped capabilities rather than receive unrestricted access to desktop internals, user data, or privileged services.

The existing `aurea-desktop-api` crate contains internal contracts between desktop workspace components. It must not currently be described as a stable public application SDK, a complete system-services framework, or a finished permission broker.

Local-first service concepts include shared file access, notifications, search integration, text services, and accessibility interfaces. A system-wide dictionary, spellchecking, autocorrection, personal dictionaries, and text substitutions are product directions, not implemented services. Optional future synchronization of contacts, calendars, mail, notes, and preferences requires a later account design and must not become a prerequisite for local use.

ChatGPT/Aurea AI integration is exploratory. It is not a currently implemented desktop service. Any future integration must clearly distinguish local processing from external API calls, require user consent, and disclose what information leaves the device.

## Technical commitments and trade-offs

The current target architecture is:
- Fedora Linux 45, initially targeting `amd64`.
- Rust as the primary language for first-party system components and applications where technically appropriate.
- Wayland-only desktop session; no X11 or XWayland compatibility layer is planned.
- Smithay as the current Wayland compositor framework.
- OpenGL ES through EGL as the exclusive AureaOS graphics rendering path.
- Flatpak and Flathub as the planned distribution route for selected third-party applications.

These choices do not guarantee compatibility with every Linux application. X11-only applications, applications requiring XWayland, and applications with OpenGL-only rendering paths require individual evaluation. No global Flathub compatibility percentage has been measured or should be claimed.

Smithay is a set of building blocks for Wayland compositors, not a complete desktop environment or a finished window manager. AureaOS remains responsible for implementing its own shell, window-management behavior, input integration, rendering, settings, accessibility, and end-user experience. See the [Smithay project](https://github.com/Smithay/smithay) and its [documentation](https://docs.rs/smithay/latest/smithay/).

## Honest implementation status

AureaOS has progressed beyond its initial compositor/bootstrap prototype. The project has a Fedora Linux 45-based live desktop that was observed running on the target Lenovo hardware during the 7–8 December 2026 session. The desktop was reported stable without visible flicker; the Launcher opened from its keyboard entry points and the Super key worked. The contextual menu was visible, but its entries were not operational. Touchpad single-tap behavior, Launcher visual and interaction refinements, Dock completion, and real-window/tiling validation remained open at that checkpoint.

This hardware observation is a verified milestone for that specific session and machine. It does not certify every ISO revision, all supported hardware, a complete desktop experience, or release readiness. Keep the evidence levels separate: CI, compilation, tests, KIWI image creation, structural ISO validation, QEMU boot, and physical hardware operation are distinct checks.

The latest CI evidence recorded in the root README is from 4 December 2026 on commit `9c71839c4fd82d2fac84e8f2348053c8d2be449b`. It passed the four listed jobs, but it is not evidence for the current feature-branch head and does not prove that an ISO was built or booted. The current documentation and Aurea Terminal work are on `feature/aurea-terminal-development`; the branch head must be checked independently before making any claim about current CI or validation.

Aurea Terminal is under active development on that feature branch. Its backend includes PTY/session, terminal parsing and screen foundations, bounded scrollback and I/O, search/selection/export, completion, tab/session management, preferences validation, semantic command and shortcut models, and integration with the shared Clipboard service. These are implementation foundations; the native application UI, menu/shortcut dispatch, graphical settings, persistent preferences and grouped end-to-end verification must not be presented as complete unless separately evidenced.

The `aurea-desktop-api` crate is the canonical, evolving internal workspace contract and an initial application-API foundation. It is not a released external SDK or a complete system-services framework. The in-memory grant repository is a development adapter, not durable production permission storage. D-Bus service implementations, production caller identity and authorization integration, consent UI, durable grant persistence and third-party developer certification remain incomplete as documented by the crate itself.

The presence of code or design documentation is not evidence that a feature is integrated, user-visible, tested or complete. Label each component according to the strongest evidence actually available: proposed, planned, specified, implemented, integrated, verified, or release-ready. Do not infer one level from another.

## Public communication rule

Describe the vision confidently, but separate it from the implementation. State what exists in source, what has compiled and been tested, what has been validated on hardware, and what remains a design goal. Do not imply that Fides, Quaero, Aurea Wallet, system passkeys, a system-wide dictionary, a public application SDK, or ChatGPT integration are already available unless the corresponding implementation and verification exist.
