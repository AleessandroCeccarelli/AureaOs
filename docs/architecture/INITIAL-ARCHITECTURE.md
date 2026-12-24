<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Initial Architecture

> **Historical snapshot — early development, superseded:** implementation-status statements in this document describe an earlier repository state and must not be used as the current project status. In particular, claims that no desktop was visible or that no Live boot had succeeded predate the December 7–8, 2026 Lenovo desktop session. The selected compositor renderer is OpenGL ES 2 through EGL. Consult `AUREAOS-DESKTOP-PLATFORM-ARCHITECTURE.md`, the current [desktop rendering pipeline](DESKTOP-RENDERING-AND-MEDIA-PIPELINE.md) and [Roadmap](../../ROADMAP.md) for current status and architecture.

## 1. Purpose

This document describes the architecture of AureaOS Roma 1.0.

It establishes clear boundaries between the Fedora foundation, AureaOS system integration, desktop infrastructure, graphics architecture, first-party applications, and third-party software.

It also records the current implementation status. Architectural goals, prototypes, and completed capabilities must be clearly distinguished.

## 2. Project Goals

AureaOS aims to deliver a coherent, reliable, and approachable Linux operating system built on Fedora Linux 45.

The initial release targets `x86_64` hardware and prioritizes:

- A reproducible and testable system foundation.
- A modern Wayland-based desktop architecture.
- An AureaOS-designed and project-maintained desktop experience.
- First-party system applications with clear responsibilities.
- Sensible defaults and consistent system behavior.
- Local user accounts without a mandatory cloud account.
- Straightforward installation, maintenance, updates, backup, and recovery.
- Clear documentation of supported hardware, limitations, dependencies, and licenses.
- Modular components with well-defined responsibilities.

AureaOS uses Fedora as its lower-level system foundation, including the kernel, drivers, firmware, services, Mesa/OpenGL ES and package repositories. Fedora is responsible for putting hardware capabilities into practice. AureaOS owns the Rust desktop environment, controls, functions, visual identity, system integration and first-party applications. The desktop must not depend on GNOME, KDE Plasma, Xfce or another desktop environment.

## 3. Architectural Principles

The architecture follows these principles:

1. **Fedora as the foundation:** reuse proven Linux infrastructure instead of unnecessarily reimplementing existing system capabilities.
2. **Separation of responsibilities:** distinguish the base operating system, AureaOS system integration, desktop components, applications, build tools, and tests.
3. **Reproducibility:** system artifacts must be produced through documented and repeatable procedures.
4. **Reliability first:** changes must be testable, documented, and introduced incrementally.
5. **Pragmatic technology selection:** open-source and proprietary components may both be selected when justified by compatibility, reliability, security, performance, usability, maintenance, licensing, and redistribution terms.
6. **Wayland-only desktop target:** Roma 1.0 is designed around Wayland without X11 or XWayland compatibility layers. The resulting application-compatibility cost is explicit and must be measured.
7. **Coherent user experience:** system components must support a consistent and accessible operating environment.
8. **No unnecessary reinvention:** AureaOS should focus on integration and features that distinguish the project.
9. **Rust as the primary language:** first-party AureaOS applications and components should use Rust where appropriate. A different language requires a documented technical reason.
10. **Modularity:** components should have explicit ownership, limited responsibilities, and well-defined communication boundaries.
11. **Clear product boundaries:** Fedora packages, AureaOS system components, and third-party applications have separate ownership and update responsibilities.

## 4. System Architecture

The system is divided into distinct layers.

### 4.1 Fedora Base

The target base is Fedora Linux 45, `x86_64`, using only the official Fedora 45 and updates repositories in the current Live image. RPM Fusion, COPR and other third-party repositories are not enabled. Btrfs remains the selected default installed filesystem. Fedora supplies the kernel, drivers, firmware, Mesa/OpenGL ES, device infrastructure and system services. AureaOS does not replace these platform components.

The repository contains a Fedora 45 KIWI NG Live image profile that builds the native AureaOS desktop into the Live root.

**Historical status at the time this section was written:** the bootstrap had not yet produced a complete or bootable AureaOS image and did not configure the final installed filesystem. This statement is superseded by the 7–8 December 2026 Lenovo desktop session recorded in the document banner and current rendering/roadmap documentation; that later observation does not, by itself, certify the current ISO artifact or installed-system layout.

Aurea Time is planned to own backup and restore. AureaOS will not use Btrfs native snapshots as its backup and restore workflow.

Fedora remains responsible for its own base packages and security updates.

See [Fedora Base](FEDORA-BASE.md) and [ISO Factory](../development/ISO-FACTORY.md) for the current image architecture and validation status.

### 4.2 AureaOS System Configuration

This layer contains AureaOS-specific configuration and integration built on top of Fedora.

Its responsibilities include:

- Base package selection.
- System defaults and configuration.
- Service configuration.
- System identity and release metadata.
- Integration of selected third-party system components.
- System-level update and maintenance policies.
- Configuration required by the AureaOS desktop and first-party applications.

These responsibilities must remain separate from desktop presentation and application-specific user interfaces.

Only requirements that have been evaluated and documented should be implemented.

### 4.3 Desktop Composition: Aurea Desktop

`aurea-desktop` is the desktop composition root.

It is responsible for bringing together the desktop session, shell, compositor, and the interfaces required by the graphical environment.

The composition root must coordinate the components without taking ownership of responsibilities that belong to them.

The Cargo workspace is defined at the repository root and its members are grouped by responsibility:

- `components/aurea-desktop` — desktop entry point and composition root.
- `Aurea-Shell/aurea-shell` — session lifecycle and event coordination.
- `Aurea-APIs/aurea-desktop-api` — shared contracts between desktop components.
- `Aurea-Platform/aurea-compositor` — Wayland compositor and graphics/display responsibilities.

The intended component relationship is:

- `aurea-desktop` composes and starts the desktop components without taking over their internal responsibilities.
- `aurea-shell` coordinates session lifecycle and events.
- `aurea-desktop-api` provides technology-neutral contracts shared between desktop components.
- `aurea-compositor` implements the Wayland compositor and owns graphics and display responsibilities.

At the time of this historical snapshot, the desktop composition architecture was an early implementation foundation. This sentence does not describe the current desktop milestone; consult the current Roadmap.

### 4.4 Desktop Session: Aurea Shell

`aurea-shell` is the component responsible for coordinating the desktop session lifecycle.

Its responsibilities include:

- Session lifecycle coordination.
- Event handling and communication between session components.
- Lifecycle transition handling.
- Compositor startup and coordination.
- Shutdown handling.

The shell and compositor are separate components. The shell owns session coordination; it does not own the compositor's rendering or display-device responsibilities.

At the time of this historical snapshot, the implementation was an early technical foundation and did not provide the final graphical shell. This status was superseded by the December 7–8, 2026 Lenovo desktop session.

### 4.5 Desktop API: Aurea Desktop API

`aurea-desktop-api` provides shared contracts for communication between desktop components.

Its purpose is to keep component boundaries explicit and reduce unnecessary coupling between implementations.

The API layer should remain independent of implementation details belonging to the shell or compositor.

Its contracts must describe responsibilities and communication interfaces rather than duplicate the internal behavior of individual components.

### 4.6 Wayland Compositor: Aurea Compositor

`aurea-compositor` is the Wayland compositor component. Its scope is Wayland protocol handling, surface/window policy, input interpretation, scene composition and OpenGL ES presentation integration. It must reuse the previous compositor integration and Fedora/Linux abstractions for device discovery, DRM/KMS, GBM, libinput, udev and session access instead of maintaining duplicate platform managers.

Its current implementation uses:

- Rust as its programming language.
- the earlier compositor framework for Wayland compositor infrastructure.
- Calloop for event-loop integration.
- libseat for session and device access integration.
- Udev for hardware discovery and events.
- Linux DRM interfaces for graphics-device and output discovery.

The following list describes source currently present in the prototype, not a commitment to keep custom platform managers. The device-discovery, GPU-inventory and DRM lifecycle portions are under audit and must be reduced to the minimum integration not already supplied by Fedora/Linux and the earlier compositor framework.

The current prototype includes:

- A Wayland server.
- Initial XDG shell integration.
- Client and toplevel surface tracking.
- An initial window-management model.
- An initial four-workspace model: mapped toplevels belong to one workspace, and render scenes include only windows on the active workspace.
- An initial Wayland seat and XKB keyboard, with libinput event routing when the DRM feature is enabled.
- Super + Ctrl + Left / Right bindings for workspace navigation.
- Conversion of mapped XDG surface trees into compositor render elements, including logical window positions and output scaling.
- DRM device discovery and management.
- DRM device event integration with the compositor event loop.
- Session pause and activation handling.
- GPU inventory and rendering preference models.
- DRM connector and display-mode discovery.
- Stable output identity generation.
- Output registration, removal, and configuration.
- Logical output layout and output reconciliation.
- Publication of registered outputs as Wayland output globals.

At the time of this historical snapshot, the compositor was not yet a complete graphical desktop. This is a historical status statement, not the current project status.

The following capabilities remain incomplete:

- A complete OpenGL ES rendering and presentation pipeline.
- Frame rendering and presentation to physical displays.
- Complete DRM/KMS mode setting.
- Full pointer, touch, and gesture handling.
- Complete window management and desktop interactions.
- Cross-GPU rendering and presentation.

GPU discovery and rendering preference selection do not establish working multi-GPU rendering.

The compositor contains an initial OpenGL ES SHM composition and DRM/KMS scanout path. The seven compiler errors found on 15 November 2026 were fixed; GitHub Actions on 17 November passed workspace compilation, DRM-feature compilation, tests, shader compilation, and an offscreen Mesa lavapipe smoke test. Physical presentation remains unverified. The generic `GlesBackend::render_frame` API remains intentionally unavailable without a generic presentation target.

### 4.7 Graphics and Display Architecture

OpenGL ES 2 through EGL using the earlier compositor integration is the sole compositor renderer and presentation path; no software-renderer fallback is planned. 

The graphics architecture is built around the Linux graphics stack, with the compositor owning the initial DRM device and output lifecycle integration.

The responsibilities are separated as follows:

- **DRM device management:** owns the lifecycle of opened DRM devices.
- **DRM device registry:** maintains discovered device metadata.
- **GPU management:** maintains GPU inventory and rendering preferences.
- **Output management:** owns registered outputs, their configuration, and logical layout.
- **Wayland integration:** publishes and removes the corresponding Wayland output globals.
- **OpenGL ES rendering:** provides the selected graphics rendering API and the planned rendering and presentation pipeline.
- **Display Intelligence:** planned system-level capability and display-policy subsystem.

The current implementation supports initial device discovery, output lifecycle management, and Wayland output publication.

OpenGL ES through EGL is selected as the exclusive rendering API. An initial physical scanout and SHM composition implementation exists in source but has not passed the latest workspace compilation or hardware validation.

The architecture includes an initial DRM/KMS presentation implementation, but does not yet provide validated, complete physical display mode setting, frame presentation, VRR control, or adaptive refresh policy.

The planned display architecture is documented in [Display Intelligence](DISPLAY-INTELLIGENCE.md).

### 4.8 Build and Validation Tools

Build tools provide the documented process for preparing and validating AureaOS system artifacts.

The current image bootstrap uses KIWI NG's `system prepare` and `system create` phases.

The package profile, complete image-generation process, and reproducible release pipeline still require validation and further development.

The final build process must distinguish Fedora base preparation from AureaOS-specific system integration and desktop components.

### 4.9 Applications and User Experience

The application and user-experience layer contains AureaOS first-party applications and the integration of third-party desktop software.

The [Application and Component Catalog](../product/APPLICATION-CATALOG.md) is the authoritative inventory of first-party applications, system tools, desktop components, and shared design resources.

The first-party Roma 1.0 product direction includes:

- **Aurea Desktop:** the AureaOS-developed, first-party graphical desktop environment and window-management experience; original project code is open source under GPL-3.0-or-later.
- **AureaOS Human Interfaces:** the shared design system and planned native UI library.
- **Aurea Wallet:** a first-party system application and an important pillar of Roma 1.0.
- **Fides:** the AureaOS file manager.
- **Quaero:** global search across applications, files, folders, and settings.
- **Aurea Store:** the official application store.
- **Aurea Update:** updates for AureaOS system components.
- **Aurea Time:** system backup and restore.

These applications and components define the intended first-party product experience. Their inclusion in the architecture does not mean they are already implemented or complete.

For Roma 1.0, established third-party applications will cover common needs such as web browsing, email, office and productivity work, and other everyday desktop tasks.

Aurea Store is a future first-party application. Flatpak is present as Fedora-provided infrastructure, but the current Live image has no Flathub or other third-party remotes configured; any future application-source integration requires an explicit product and security decision.

Third-party applications remain distinct from AureaOS first-party products.

AureaOS will maintain separate update responsibilities for:

1. Fedora base packages.
2. AureaOS system components and first-party system software.
3. Flatpak applications.

The graphical desktop UI and first-party end-user applications remain under development or planned.

## 5. Component Boundaries

The architecture must preserve clear ownership between components.

| Component | Primary responsibility |
|---|---|
| Fedora base | Kernel, core system packages, and Linux infrastructure |
| AureaOS system configuration | Distribution defaults, services, and system integration |
| `aurea-desktop` | Desktop composition and component startup |
| `aurea-shell` | Desktop session lifecycle and coordination |
| `aurea-desktop-api` | Technology-neutral desktop contracts |
| `aurea-compositor` | Wayland server, surfaces, outputs, and compositor responsibilities |
| DRM device management | DRM device discovery and lifecycle |
| GPU management | GPU inventory and rendering preferences |
| Output management | Output registration, configuration, and logical layout |
| OpenGL ES rendering | Selected graphics rendering and presentation architecture |
| Display Intelligence | Planned display capability analysis and display policy |
| AureaOS first-party applications | Product-specific user-facing workflows |
| Aurea Store | Application discovery and installation integration |
| Flatpak ecosystem | Third-party application execution, sandboxing, and updates |

The shell and compositor must remain separate components.

The desktop composition root coordinates the desktop components but must not absorb their internal responsibilities.

The desktop API must remain focused on shared contracts rather than implementation-specific behavior.

Display policy must not become an uncontrolled responsibility of the compositor. The compositor provides output lifecycle and presentation information, while the planned Display Intelligence subsystem coordinates higher-level display decisions.

No two components should independently own the same device lifecycle or compete to apply the same display configuration.

## 6. Repository Organization

The repository contains the Fedora KIWI image description, bootstrap/build/validation scripts, design resources, and Rust desktop components.

The principal project areas include:

```text
AureaOs/
├── Aurea-APIs/
│   └── aurea-desktop-api/
├── Aurea-Shell/
│   └── aurea-shell/
├── Aurea-Platform/
│   └── aurea-compositor/
├── Aurea-Terminal/
├── Aurea-Design/
├── components/
│   ├── aurea-desktop/
│   ├── aurea-media/
│   └── aurea-human-interfaces/
├── docs/
│   ├── architecture/
│   ├── human-interfaces/
│   └── product/
├── tools/
│   └── build/
├── README.md
├── ROADMAP.md
├── TECHNOLOGY.md
├── VISION.md
├── PHILOSOPHY.md
├── PRODUCT_EXPERIENCE.md
├── CONTRIBUTING.md
└── LICENSE



## 10. Project Licensing

AureaOS uses *first-party* to identify software designed, developed, and maintained as part of the AureaOS project. It does not mean closed-source or proprietary licensing. The current license for original project work is GPL-3.0-or-later, subject to file-level notices and third-party license boundaries.

Original AureaOS project work is currently licensed under **GPL-3.0-or-later**. The AureaOS product layer is first-party and project-maintained, but it is not currently closed-source or separately licensed on that basis. Product ownership, branding, design control, and software licensing are distinct matters. Third-party dependencies and assets retain their own licenses. Any future licensing or distribution-model change remains undecided and requires a separate legal and contributor-rights review.
