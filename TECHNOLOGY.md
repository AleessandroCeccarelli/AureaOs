<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Technology Principles

## Universal desktop, multimedia and accessibility strategy

AureaOS must serve children, older adults, first-time users, students, creative and office professionals, administrators and developers through one coherent desktop. Accessibility, multimedia and productivity are foundational product requirements.

The project adopts a three-lane technology policy: mature Fedora-compatible foundations for critical system paths; established Linux infrastructure integrated behind AureaOS-owned UX and APIs; and isolated research prototypes for new or immature technologies. Experimental components must not silently become release dependencies.

The detailed technology map, adoption criteria, multimedia boundaries, portal strategy, accessibility targets, UI-toolkit evaluation criteria and immediate priorities are maintained in [Universal Desktop and Technology Strategy](docs/architecture/UNIVERSAL-DESKTOP-TECHNOLOGY-STRATEGY.md).

## 1. Platform and Product Architecture

### Fedora-first technology and dependency policy

Fedora Linux 45 is the reference source for native platform packages, libraries, development headers, system services and the Rust build toolchain. AureaOS must reuse Fedora's maintained implementations rather than ship parallel copies. Cargo remains the dependency manager for Rust workspace crates; Fedora-packaged Rust crates are preferred when they are compatible with the project's build and API needs. Exact dependency pins and Git forks require a documented technical reason and an upgrade/removal condition. The detailed, normative rules are in [Fedora Technology and Dependency Policy](docs/architecture/FEDORA-TECHNOLOGY-AND-DEPENDENCY-POLICY.md).

**First-party does not mean closed-source.** AureaOS develops and maintains its own desktop environment, shell, compositor integration, system services, and named applications. These are first-party AureaOS components, but original project code is released under GPL-3.0-or-later unless a file explicitly states another license. In public descriptions, use *AureaOS-developed*, *first-party*, or *AureaOS-native* rather than *proprietary* when referring to code ownership or architecture. See [Project identity and terminology](docs/PROJECT-IDENTITY-AND-TERMINOLOGY.md).

AureaOS Roma 1.0 targets Fedora Linux 45 on amd64 (x86-64).

AureaOS is a GUI-first Linux distribution targeting a Wayland-only desktop session. No X11 or XWayland compatibility layer is planned; this is a deliberate compatibility constraint, not a claim that all existing Linux applications will work.

Its architecture is divided into two principal layers:

* Fedora foundation: provides the Linux kernel, drivers, firmware, core system packages, and established Linux infrastructure.
* AureaOS product layer: provides the desktop environment, system integration, user experience, and first-party applications developed specifically for AureaOS.

Fedora is the technical foundation, not the identity of the desktop experience.

### System update authority

**Aurea Update is the only official and supported system-update mechanism for an installed AureaOS system.** Direct Fedora/DNF updates, PackageKit update operations, unattended package updates and external RPM update agents are unsupported because they bypass AureaOS compatibility qualification and can break the integrated desktop or boot stack. Fedora repositories are upstream/build inputs, not an authorized runtime update channel. The project does not have enterprise-scale maintenance infrastructure and will publish only the package sets it can qualify and maintain. This policy is adopted; runtime enforcement is a release gate, not an already completed feature. See [AureaOS Update Policy](docs/architecture/UPDATE-POLICY.md).

AureaOS owns the design and development of its upper system layer. This does not mean that every application available to users must be developed by the project.

For the first release, AureaOS will combine its own integrated desktop and essential system applications with selected third-party applications distributed through Aurea Store.

See Fedora Base for the bootstrap implementation and its current limitations.

## 2. Technology Selection Principles

Technologies must be selected according to the needs of AureaOS and its users.

Open-source and proprietary software or firmware may be considered when technically justified and legally distributable.

Evaluate each component for:

* Compatibility and reliability on the target platform.
* Security, maintenance, and upstream support.
* Performance and resource use.
* Usability, accessibility, and system integration.
* License, attribution, redistribution, patent, and other applicable terms.
* Long-term sustainability and available alternatives.

AureaOS should reuse mature Linux infrastructure rather than rewrite established technologies without a clear reason.

Development effort should focus on the components that define the AureaOS experience and the integration that makes the system coherent.

Original AureaOS project work is currently licensed under **GPL-3.0-or-later**, including the AureaOS-developed desktop, system components, first-party applications, documentation, and project-authored design-system source unless a specific file clearly identifies a different license for third-party material. First-party product ownership does not mean closed-source distribution: the current source-licensing policy applies to the original AureaOS work.

Third-party components retain their own licenses. GPL-3.0-or-later does not automatically apply to third-party components merely because they are used by AureaOS. Any future change to the project licensing or distribution model is undecided and must be evaluated separately, including copyright ownership, contributor permissions, and license obligations.

## 3. Programming Language

Rust is the primary programming language for AureaOS-developed system components and first-party applications.

This includes the desktop environment, system services, and graphical applications wherever technically appropriate.

A different language may be used when a component has a clear technical reason. The exception and its maintenance implications should be documented.

This policy does not require third-party applications, drivers, firmware, libraries, or infrastructure to use Rust.

## 4. Desktop and Graphics Architecture

AureaOS targets a **Wayland-only** desktop session. X11 and XWayland are excluded. AureaOS first-party desktop, shell, UI and system-application code is written in Rust. The runtime must not depend on GNOME, KDE Plasma, Xfce or another desktop environment or its framework libraries.

The desktop is developed as an AureaOS-owned environment, with separate responsibilities for the shell, compositor, system services, and user-facing applications.

### Compositor migration target

AureaOS is moving to a fully native Wayland compositor and platform stack. Smithay is a temporary implementation dependency being removed; it is not an approved long-term integration layer. AureaOS will implement and own its compositor services, protocol integration, input/video backends, state and lifecycle. Fedora/Linux remains the foundation for kernel drivers, firmware, DRM/KMS, Mesa EGL/GLES, udev, libinput and libseat. AureaOS must use those maintained Linux interfaces directly rather than recreate drivers or retain Smithay as an intermediary.

The current Rust workspace contains seven crates:

* `aurea-desktop`: desktop entry point and composition root.
* `aurea-shell`: session lifecycle and desktop experience coordination.
* `aurea-desktop-api`: shared contracts between first-party components.
* `aurea-compositor`: Wayland surfaces, window/input policy, scene composition and OpenGL ES/EGL presentation integration.
* `aurea-capture`: capture request and session-coordination core.
* `aurea-media`: bounded media inspection and decoding.
* `aurea-color`: shared color and color-management foundations.

These are software boundaries, not permission to duplicate Fedora's platform services. AureaOS must not recreate kernel drivers, GPU drivers, libinput, udev, libseat, Mesa, DRM or GBM infrastructure. It must own its integration, policies, compositor services and lifecycle through direct Linux interfaces, without Smithay. Existing modules are subject to the audit described in [Service Ownership and Smithay Removal Plan](docs/architecture/SMITHAY-SERVICE-OWNERSHIP-MATRIX.md).

The desktop has been observed running on physical Lenovo hardware. Full input behavior, touchpad interaction, window management, shared Rust-native controls, broader hardware coverage and release validation remain outstanding. A successful session on one test machine is a milestone, not proof of complete platform support.

### OpenGL ES and EGL

OpenGL ES 2 through EGL, using Fedora/Mesa for the graphics implementation, is the selected hardware rendering path for the AureaOS-owned renderer. The renderer and presentation lifecycle belong to AureaOS and must not depend on Smithay. The desktop remains Wayland-only; choosing GLES does not introduce X11 or XWayland. The project does not define a parallel graphics API or a software-rendering fallback.

The compositor source of truth is the AureaOS renderer contract and its EGL/GLES implementation. Keep the build, package set, shaders, features and runtime checks aligned with OpenGL ES/EGL. Preserve DRM/KMS, GBM, DMA-BUF and synchronization only where required by the active GLES presentation path.

AureaOS must integrate directly with the maintained EGL/GL, DRM/KMS, GBM, libinput, udev and libseat interfaces supplied by Fedora/Linux. Fedora/Mesa owns drivers and userspace graphics implementation. AureaOS must not maintain a duplicate GPU inventory, driver stack, kernel driver or replacement for standard Linux infrastructure; its own services own orchestration, policy, protocol handling and lifecycle.

DMA-BUF import, modifiers, direct scanout, HDR, explicit synchronization and multi-GPU rendering are optional optimizations. They are not prerequisites for the first visible desktop.

### Screen capture and recording (partial implementation foundation)

AureaOS is developing a first-party capture capability for screenshots and screen recording. It is a system capability, not compositor-owned application logic. Source foundations now include bounded capture sessions/frames, a session-bound inbox, broker-backed authorization checks and an explicit GLES2/EGL offscreen screenshot adapter with synchronous readback. The active output loop, capture-session delivery, portal/UI, PNG export, recording and PipeWire audio paths are not complete.

- The shell owns capture entry points, source selection UI, global shortcut dispatch, persistent recording status and user stop controls.
- The compositor owns trusted Wayland surface/output state and the authorized delivery of final composed frames. It must not own video encoding, audio mixing or destination-file management.
- A dedicated capture service coordinates authorized sessions, source lifetime, cancellation, output handling and permission checks.
- Native capture must reuse the compositor's final composed-frame path and use bounded asynchronous readback appropriate to the active GLES/EGL backend; it must not introduce a second renderer or stall presentation for every frame.
- PipeWire transports audio and, where appropriate, video streams. WirePlumber manages audio routing and policy. GStreamer is the planned media encoding and muxing framework, subject to package, codec, licensing and hardware-capability validation.
- System audio and microphone capture are separate permission-controlled sources. A combined recording must preserve synchronization; separate tracks should remain possible rather than forcing an irreversible mix.
- PNG is the planned screenshot output. Recording containers and codecs must be selected from validated installed capabilities; hardware encoding is optional, with a tested software fallback.

The XDG Screenshot and ScreenCast portal interfaces are the interoperability path for sandboxed applications. AureaOS must implement only the versions and source types it can actually support. ScreenCast video availability must not be mistaken for a guarantee of system-audio capture; audio requires its own PipeWire source and permission flow.

The Wayland `ext-image-copy-capture-v1` protocol may be evaluated as it matures, but it is not a required foundation while it remains staging. The deprecated `wlr-screencopy` protocol is not an architectural dependency.

See [Screen Capture and Recording](docs/architecture/SCREEN-CAPTURE-AND-RECORDING.md) for ownership, security, pipeline and validation requirements.

### User interface technologies

AureaOS first-party UI must be implemented in Rust and must not depend on a desktop-environment toolkit or shell framework. The project owns AureaOS Human Interfaces and its shared native control library. The exact Rust rendering/text/widget crates remain subject to evaluation; do not introduce GTK/GNOME, Qt/KDE or Xfce framework dependencies as a shortcut.

The project will evaluate Rust crates and system integration libraries for individual first-party components according to:

* Integration with AureaOS.
* Performance and resource use.
* Accessibility and input support.
* Consistency with AureaOS Human Interfaces.
* Maintainability and long-term sustainability.

CSS is currently used for design tokens and web-oriented theme resources. Its presence does not imply that the Rust-native toolkit or shared native component library has been implemented.

See the Application and Component Catalog for per-component language and technology status.

### Local-first system APIs (planned)

The desktop must remain useful without an online account. First-party capabilities should expose stable, documented, permission-controlled interfaces to compatible applications, with IPC and sandbox boundaries designed explicitly. The existing `aurea-desktop-api` crate currently holds internal desktop-component contracts; it is **not yet** a public application SDK or a completed system-services framework. A system-wide dictionary, spelling suggestions, autocorrection and personal text substitutions are proposed local services. Future account synchronization is optional and out of scope for the current implementation.

## 5. AureaOS-Owned System Layer

The upper product layer is developed and maintained by AureaOS.

The first-release direction includes:

* Aurea Desktop: the native desktop environment, graphical shell, and window-management experience.
* Aurea Wallet: an important first-party system application and core part of the Roma 1.0 product.
* Fides: the AureaOS file manager.
* Quaero: global search across applications, files, folders, and settings.
* Aurea Store: the first-party graphical application store.
* Aurea Update: the update experience for AureaOS-specific system components.

These components must share a consistent design language, accessible interactions, clear system boundaries, and appropriate integration with system services.

They are not intended to be replaced by unrelated desktop environments or generic applications.

Their implementation status and detailed scope are documented in the Application and Component Catalog and Roadmap.

## 6. Third-Party Applications and Aurea Store

AureaOS will not attempt to develop every common desktop application from scratch for Roma 1.0.

Applications such as web browsers, email clients, and office suites will initially be provided by established third-party projects.

This allows the project to concentrate on the desktop, system integration, Wallet, file management, global search, and application distribution experience.

Aurea Store is an AureaOS-developed application that integrates with Flathub and Flatpak.

Its intended responsibilities include:

* Discovering applications available through the configured Flathub catalog.
* Presenting application descriptions and relevant information.
* Installing and removing Flatpak applications.
* Launching installed applications.
* Managing application updates.
* Explaining application permissions and sandbox access in understandable language.

Third-party Flatpak applications run within their respective sandbox environments.

The Store must make application origin, permissions, and relevant security information understandable to users.

Flatpak is the distribution and execution mechanism for third-party applications. It is not the foundation of Aurea Desktop or a replacement for AureaOS first-party system components.

AureaOS must evaluate application provenance, maintenance, permissions, security, and licensing. Availability through a graphical store does not automatically guarantee that an application is safe.

## 7. Updates and Distribution Boundaries

AureaOS separates software maintenance into three distinct domains.

### Fedora base updates

Fedora packages, the Linux kernel, security updates, drivers, and underlying system infrastructure are maintained through the configured Fedora repositories.

### AureaOS system updates

AureaOS-specific components are maintained through a separate project-managed update mechanism.

This includes the desktop environment, system services, and first-party applications distributed as part of the AureaOS product.

The update mechanism, signing, compatibility rules, and recovery behavior still need to be designed and validated.

### Third-party application updates

Flatpak applications are managed through Aurea Store and their configured Flatpak remotes, including Flathub.

Their installation and update lifecycle remains distinct from Fedora base packages and AureaOS system updates.

The three domains must have clear ownership and must not silently interfere with one another.

## 8. Other System Infrastructure

AureaOS intends to reuse established Linux infrastructure for essential system capabilities.

The current or intended technical direction includes:

* systemd for system startup and service management.
* PipeWire and WirePlumber for audio infrastructure.
* NetworkManager for network connectivity.
* DRM/KMS for graphics-device and display management.
* GRUB2 as the UEFI-only boot manager; Secure Boot is disabled for Roma 1.0. dracut initramfs is the selected boot-artifact direction, subject to Fedora integration validation.
* Btrfs as the selected default installed filesystem.
* Udev for hardware discovery and device events.

The exact package selection, service configuration, integration, and release behavior must be validated during development.

Btrfs is the selected default filesystem, but AureaOS does not intend to use native Btrfs snapshots as its backup and restore workflow. Aurea Time is responsible for the planned backup and recovery experience.

## 9. Compatibility, Drivers, and Firmware

AureaOS aims to provide reliable hardware support on its target platform.

Open-source and proprietary drivers or firmware may be considered according to compatibility, performance, security, maintenance, licensing, and redistribution conditions.

The project should prefer the solution that provides the most reliable and sustainable result for supported hardware.

The use of proprietary components must be documented and must respect their applicable distribution terms.

## 10. Modularity and Maintainability

AureaOS components must have clearly defined responsibilities and interfaces.

The project follows a modular architecture:

* Components own their specific responsibilities.
* Shared functionality must have a clear purpose and interface.
* Technology-specific implementation details should remain within the components that own them.
* System-wide policy must not be duplicated across unrelated components.
* Files and modules should be organized around coherent responsibilities.

The guiding development principle is:

One file, one responsibility.

This does not mean creating unnecessary files or fragmenting a component into tiny modules. The objective is a structure that remains understandable, testable, and maintainable as the system grows.

## 11. Guiding Principle

AureaOS should build what defines its identity and reuse what the Linux ecosystem already does well.

Fedora provides the foundation. AureaOS builds the desktop and integrated system experience. Established third-party applications extend the product where developing replacements would not be a responsible first-release priority.

The goal is not to reinvent everything.

The goal is to create a coherent operating system whose parts work together naturally.