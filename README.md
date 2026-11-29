<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

<p align="center">
  <img src="assets/AureaOS-Social-Preview.jpg" alt="AureaOS — a golden A inspired by the Colosseum" width="800">
</p>

# AureaOS

**Take the simplicity people love in operating systems, and shape it to fit Linux.**

> **[The human–AI partnership behind AureaOS](AUREAOS_HUMAN_AI_PARTNERSHIP.md)** — a small record of the human vision and AI-assisted work that are helping turn this project from ideas into code.

AureaOS is a Linux distribution project built on Fedora Linux 45 for `amd64` (x86-64). Its first release is **AureaOS Roma 1.0**.

AureaOS aims to make Linux feel natural, coherent, and designed to respect users. Fedora provides the lower-level system foundation, while AureaOS develops its own desktop experience, system integration, visual identity, and core applications.

## Project Status

**Latest fully green GitHub Actions run (Ubuntu 24.04, 18 November 2026; commit `12cddaa8fe35dff6d8b5e1eece5c5f70ce267424`):** Rust formatting, workspace build and tests, and the Rust dependency security-audit job all passed. See [CI run 44290834407](https://github.com/AleessandroCeccarelli/AureaOs/actions/runs/44290834407). This validates the checks configured in CI; it does not verify physical DRM/KMS output, a complete graphical desktop, or a bootable installation image. The separate [security audit](docs/security/SECURITY-AUDIT-2026-11-13.md) records outstanding hardening work and the known transitive `cgmath 0.18.0` advisory; a successful CI audit job must not be interpreted as a warning-free dependency report. See also [Vulkan / DRM scanout status](docs/architecture/VULKAN-SCANOUT-STATUS.md).


AureaOS is in an early prototype stage. The repository includes a minimal Fedora KIWI bootstrap, package manifests, design resources, and initial Rust components for the desktop session.

The project has progressed beyond its initial bootstrap stage. Its first system components are being developed as independent, modular Rust projects.

The Rust workspace is organized under `components/` and currently contains five crates:

- **`aurea-desktop`** — the desktop entry point and composition root. It wires the desktop components together; it is not yet a finished desktop session or graphical interface.
- **`aurea-shell`** — coordinates session lifecycle, events, compositor startup, and shutdown.
- **`aurea-desktop-api`** — provides shared contracts between desktop components.
- **`aurea-capture`** — provides the technology-independent capture request and session-coordination core; media and compositor adapters are not implemented yet.
- **`aurea-compositor`** — implements the early Smithay-based Wayland compositor and owns compositor, graphics-device, and output responsibilities.

The shell, compositor, API, and composition root are separate components with explicit responsibilities. Their presence in the workspace does not mean that Aurea Desktop is complete.

The compositor also includes foundational graphics-device and display-output management:

- DRM device discovery and device lifecycle management.
- GPU inventory and rendering-preference foundations.
- Udev event handling for device discovery and removal.
- DRM device event integration with the compositor event loop.
- Display-output registration and removal.
- Wayland output publication and lifecycle management.

These capabilities represent an important step in the graphics architecture, but they do not yet constitute a complete display system.

AureaOS is not yet a usable graphical desktop. Several essential capabilities remain under development:

- Physical DRM/KMS validation of the now-compiling Vulkan SHM scene-composition and scanout path. GitHub Actions has verified workspace compilation, DRM-feature compilation, tests, shader compilation, and an offscreen lavapipe smoke test; physical output remains unverified.
- Complete DRM/KMS display configuration, robust output recovery, and full session validation.
- Complete keyboard, pointer, touch, and gesture input handling.
- Full window management and desktop interaction.
- A finished graphical shell and integrated system applications.
- A complete, bootable AureaOS installation image.

The Fedora KIWI bootstrap profile also requires further validation and does not currently produce a complete bootable installation image.

Visual tokens, themes, icons, illustrations, and wallpapers are present as design assets. Their presence does not mean a working desktop or shared application library exists.

## Product Direction

AureaOS is planned as a coherent, GUI-first desktop with graphical workflows for everyday use.

The terminal remains available for advanced users, developers, and administrators. Ordinary desktop operations should not require terminal commands.

The desktop should provide a consistent environment in which system tools, applications, settings, notifications, and everyday workflows feel like parts of the same operating system.

AureaOS aims to reduce unnecessary configuration and provide sensible defaults without preventing users from making meaningful choices.

### Core AureaOS Experience

The first release, Roma 1.0, focuses on an AureaOS-designed and project-controlled desktop experience and a selected group of first-party applications:

- **Aurea Desktop:** the graphical desktop environment, shell, and window management.
- **AureaOS Human Interfaces:** shared design system and the planned native UI component library.
- **Aurea Wallet:** a first-party system application and an important pillar of the AureaOS experience.
- **Fides:** the graphical file manager.
- **Quaero:** global search for applications, files, folders, and settings.
- **Aurea Store:** the official graphical application store.
- **Aurea Update:** system updates for AureaOS components.
- **Aurea Time:** system backup and restore, from individual files through the full system.

The scope and implementation of these components remain under development. Their inclusion describes the current Roma 1.0 product direction, not completed functionality.

### Third-Party Applications

AureaOS will not attempt to develop every desktop application from scratch for its first release.

Common application categories will initially be covered by established third-party software, including:

- Web browsers.
- Email clients.
- Office and productivity suites.
- Other useful desktop applications.

Aurea Store will integrate with **Flathub** as an application source and **Flatpak** for application installation, execution, sandboxing, and updates.

Third-party applications will run in their respective sandbox environments. They remain separate from AureaOS first-party applications and system components.

Future releases may introduce first-party alternatives for selected application categories when development resources and technical priorities make this practical.

## Technical Direction

AureaOS follows a modular architecture and aims to reuse established Linux infrastructure wherever it makes technical sense.

Its current technical direction includes:

- Fedora Linux 45, `amd64`.
- Btrfs as the selected default installed filesystem.
- Wayland-only desktop target (no X11 or XWayland compatibility layer planned).
- Rust as the primary programming language for first-party AureaOS development where appropriate.
- Smithay as the current Wayland compositor framework.
- Wayland protocols for desktop communication.
- Calloop for event-loop integration.
- libseat for session and device access management.
- DRM and Udev for graphics-device discovery and output lifecycle foundations.
- Vulkan as the selected and exclusive graphics rendering API (no OpenGL rendering backend planned).
- PipeWire for multimedia infrastructure.
- NetworkManager for network management.
- systemd for system and service management.
- GRUB2 as the hybrid BIOS/UEFI bootloader generated by KIWI NG, with the KIWI Live dracut module. Secure Boot is disabled for Roma 1.0. See [GRUB2 and dracut Live boot](docs/architecture/GRUB2-AND-DRACUT-BOOT.md).
- Separate update domains for Fedora base packages, AureaOS system components, and Flatpak applications.
- Flatpak and Flathub for third-party application distribution.

The selected technologies do not imply that their complete integration is already implemented.

In particular, full Vulkan scene composition, physical scanout validation, complete display configuration, and the final bootable system image remain under development.

Aurea Time will own system backup and restore. Btrfs native snapshots are not the planned backup and restore workflow.

Open-source and proprietary third-party components may be considered, subject to technical, licensing, security, and distribution review.

## Local-first Desktop Services (Design Direction)

The long-term product goal is to preserve familiar desktop workflows rather than require people moving from Windows or macOS to relearn basic computing. Essential desktop functions must work locally without a mandatory cloud account. Each first-party desktop capability should eventually expose a documented, permission-controlled interface for compatible applications. System-wide spelling, autocorrection, personal dictionaries, and text substitutions are proposed capabilities, **not implemented services**. Optional account-based synchronization of contacts, calendars, mail, notes, and preferences is a later-stage idea, not a requirement for local desktop use.

Application compatibility is an explicit risk: a Wayland-only, Vulkan-only compositor does not imply that all Flatpak/Flathub applications will work. X11-only applications, XWayland requirements, and OpenGL-dependent applications need individual compatibility evaluation. No percentage of Flathub compatibility has been established.

## Documentation

The repository includes documentation covering the project's vision, philosophy, architecture, technical direction, product experience, development roadmap, and design resources.

The main documentation files are:

- [Vision](VISION.md) — goals and intended user experience.
- [Philosophy](PHILOSOPHY.md) — project principles.
- [Product experience](PRODUCT_EXPERIENCE.md) — planned workflows and components.
- [Technology principles](TECHNOLOGY.md) — technical direction and selection criteria.
- [Project identity and terminology](docs/PROJECT-IDENTITY-AND-TERMINOLOGY.md) — explains first-party ownership, open-source licensing, local-first services, and the Wayland/Vulkan compatibility trade-offs.
- [Roadmap](ROADMAP.md) — development status and priorities.
- [Development records](docs/development/README.md) — chronological engineering diary, verification results, known limitations, and next actions.
- [Documentazione in italiano](docs/it/README.md) — visione, filosofia, scelte tecnologiche, roadmap, interoperabilità e diario di bordo tradotti in italiano.
- [Application and Component Catalog](docs/product/APPLICATION-CATALOG.md) — authoritative inventory of first-party apps, tools, desktop components, services, and shared design resources.
- [Initial architecture](docs/architecture/INITIAL-ARCHITECTURE.md) — system layers and open decisions.
- [Universal Desktop and Technology Strategy](docs/architecture/UNIVERSAL-DESKTOP-TECHNOLOGY-STRATEGY.md) — universal usability, accessibility, multimedia, productivity, technology maturity lanes, interoperability, and research policy.
- [Aurea Link and Aurea Share](docs/architecture/AUREA-LINK-SHARE.md) — local-first sharing between devices and the system-wide Share experience.
- [Aurea Share Online Integrations](docs/architecture/AUREA-SHARE-ONLINE-INTEGRATIONS.md) — provider APIs, OAuth, capability limits, security and service-specific adapters.
- [Minimum hardware requirements](docs/architecture/HARDWARE-REQUIREMENTS.md) — the vendor-neutral Roma 1.0 CPU, memory, Vulkan, DRM/KMS, and GBM support floor.
- [Fedora base](docs/architecture/FEDORA-BASE.md) — current bootstrap implementation and limitations.
- [GRUB2 and dracut initramfs architecture](docs/architecture/SYSTEMD-BOOT-AND-dracut initramfs.md) — UEFI-only boot policy, first-release Secure Boot scope, dracut initramfs direction and recovery integration.
- [Fedora package manifests](debian/packages/README.md) — package groups and profile status.
- [External Services Register](docs/architecture/EXTERNAL-SERVICES.md) — hosting platforms, package sources, and planned external integrations.
- [Planned applications](docs/product/PLANNED-APPLICATIONS.md) — candidate first-party applications.
- [Planned system tools](docs/product/PLANNED-SYSTEM-TOOLS.md) — printer, scanner, and resource-monitor requirements.
- [AureaOS Human Interfaces](docs/human-interfaces/README.md) — design resources and planned shared UI library.
- [Contributing](CONTRIBUTING.md) — ways to contribute.
- [License](LICENSE) — license for original AureaOS work.

## Guiding Idea

**“La tecnologia è bella quando c’è e non si vede.”**

*Technology is beautiful when it is there, but you barely notice it.*

The interface should help people do what they want without getting in their way.

Technology should support the experience rather than become an obstacle. The system should feel coherent, predictable, and approachable, allowing people to concentrate on what they want to accomplish.

## License

Original AureaOS work is released under the GNU General Public License version 3 or later (GPL-3.0-or-later), unless stated otherwise. Third-party software and assets remain subject to their own licenses and terms.


## Licensing

Original AureaOS project work is currently distributed under **GPL-3.0-or-later**, including the desktop, system components, first-party applications, documentation, and design-system source authored for the project, unless a specific file clearly identifies a different license for third-party material.

AureaOS product ownership and visual identity are separate from software licensing. Describing the desktop, Store, or applications as AureaOS-owned or first-party does not mean that their source code is closed or exempt from the current project license. Third-party components retain their own licenses and notices.

The project is not adopting a proprietary or dual-licensing model at this stage. Any future change to the licensing or distribution model is an open strategic decision and must be reviewed separately, with attention to copyright ownership, contributor permissions, and applicable license obligations.


## Current engineering checkpoint — 28 November 2026

AureaOS development remains focused on the native desktop and its first-party applications. The Rust desktop composition root, Aurea Shell, and Smithay/DRM/Vulkan compositor are evolving prototypes, not a finished graphical environment.

The first GRUB2 + dracut initramfs Fedora Linux 45 Live ISO has now been generated. The user verified its SHA-256, ISO9660 structure, UEFI El Torito image, protective MBR/GPT and 256 MiB EFI partition. A physical Ventoy test on a Lenovo confirmed that GRUB2/dracut initramfs starts Fedora kernel 6.12.118 and reaches initramfs, but Fedora live-boot fails with `Unable to find a medium containing a live file system`. The Ventoy exFAT partition and `AureaOS.iso` file are visible and mountable from initramfs; the Live desktop has not been reached.

A source-level mitigation now embeds `findiso=/AureaOS.iso` in the dracut initramfs command line and the image validator checks for it. This change is committed but has not yet been included in a rebuilt ISO or tested on hardware. Therefore the current ISO is structurally validated but **not yet proven to boot successfully**. The next step is to pull the latest `main` on Fedora, resume the preserved Fedora payload build, inspect the new dracut initramfs command line and validation report, then repeat the Ventoy test. Do not claim Live boot success until the desktop appears.

The installer, disk partitioning, Btrfs installation, update and recovery flows remain deferred. See the [ISO Factory procedure](docs/development/ISO-FACTORY.md), [Italian development diary](docs/it/DIARIO-DI-BORDO.md), [English development log](docs/development/DEVELOPMENT-LOG.md), and [mandatory internal assistant handoff](tools/iso/INTERNAL-ASSISTANT-HANDOFF.md).
