<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

<p align="center">
  <img src="assets/AureaOS-Social-Preview.jpg" alt="AureaOS — a golden A inspired by the Colosseum" width="800">
</p>

# AureaOS

**Take the simplicity people love in operating systems, and shape it to fit Linux.**

> **[The human–AI partnership behind AureaOS](AUREAOS_HUMAN_AI_PARTNERSHIP.md)** — a small record of the human vision and AI-assisted work that are helping turn this project from ideas into code.

AureaOS is a Linux distribution project built on Fedora Linux 45 for `x86_64`. Its first release is **AureaOS Roma 1.0**.

AureaOS aims to make Linux feel natural, coherent, and designed to respect users. Fedora Linux 45 provides the kernel, drivers, firmware, services, package ecosystem and maintained system infrastructure. AureaOS develops its own Rust desktop environment, UI toolkit, system integration, visual identity and first-party applications. The desktop is not based on GNOME, KDE Plasma, Xfce or another desktop environment.

AureaOS is an independently branded Fedora-derived distribution. It is not an official Fedora Spin or Fedora Remix and is not affiliated with or endorsed by the Fedora Project or Red Hat. Fedora names and marks are used only to identify the upstream software foundation; the shipped product identity and artwork are AureaOS-owned.

## Project Status

**Latest verified CI (4 December 2026):** [Run 47314904682](https://github.com/AleessandroCeccarelli/AureaOs/actions/runs/47314904682) passed all four jobs on commit `a5c54d68c0e82b8638fbceae7dadb4297a9f6742`: Rust formatting, Rust dependency security audit, Fedora 45 native media and desktop compatibility, and Fedora 45 build/test workspace. This confirms automated source checks, not physical DRM/KMS output, KIWI ISO creation, QEMU boot, or Lenovo hardware operation. Those remain separate validation gates. See [GitHub Actions](https://github.com/AleessandroCeccarelli/AureaOs/actions), the [security audit](docs/security/SECURITY-AUDIT-2026-11-13.md), and [Desktop rendering and media pipeline](docs/architecture/DESKTOP-RENDERING-AND-MEDIA-PIPELINE.md).

AureaOS is in an early prototype stage. The repository includes a Fedora 45 KIWI Live image profile, a native desktop build hook, ISO validation scripts, design resources, and the Rust components for the desktop session. The first end-to-end ISO attempt did not produce an accepted bootable system: a previous Ventoy test stopped in initramfs because the expected live script was missing. KIWI build, structural validation, UEFI virtual boot and physical boot remain release gates.

The project has progressed beyond its initial bootstrap stage. Its first system components are being developed as independent, modular Rust projects.

The Rust workspace is organized under `components/` and currently contains nine crates:

- **`aurea-desktop`** — the desktop entry point and composition root. It wires the desktop components together; it is not yet a finished desktop session or graphical interface.
- **`aurea-shell`** — coordinates session lifecycle, events, compositor startup, and shutdown.
- **`aurea-desktop-api`** — provides shared contracts between desktop components.
- **`aurea-capture`** — provides the technology-independent capture request and session-coordination core; media and compositor adapters are not implemented yet.
- **`aurea-compositor`** — implements the early Smithay-based Wayland compositor and owns compositor, graphics-device, and output responsibilities.
- **`aurea-media`** — owns bounded native media inspection and decoding adapters.
- **`aurea-human-interfaces`** — contains the first-party Rust UI primitives and accessible control contracts; the complete native component library remains under development.
- **`aurea-color`** — owns shared color types and color-management foundations.
- **`aurea-power-manager`** — provides the systemd-logind power-action integration used by the Shell.

The shell, compositor, API, and composition root are separate components with explicit responsibilities. Their presence in the workspace does not mean that Aurea Desktop is complete.

The current compositor contains early graphics and output integration. This code is subject to an architecture audit: Fedora/Linux, Mesa, libinput, udev, libseat and Smithay must own their respective platform responsibilities wherever supported APIs exist. AureaOS must retain only the compositor-specific integration, scene composition, desktop policy and presentation work. The presence of custom GPU/DRM modules is not a commitment to maintain a parallel hardware stack.

AureaOS is not yet a usable graphical desktop. Several essential capabilities remain under development:

- Physical DRM/KMS validation of the Smithay GLES2/EGL scene-composition and scanout path remains outstanding.
- Complete DRM/KMS display configuration, robust output recovery, and full session validation.
- Complete keyboard, pointer, touch, and gesture input handling.
- Full window management and desktop interaction.
- A finished graphical shell and integrated system applications.
- A complete, bootable AureaOS installation image.

The Fedora KIWI image pipeline is implemented in the repository, but its first end-to-end build and boot tests are still pending.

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
- **Visio:** the first-party video-only player; standalone audio playback belongs to a separate future application.
- **Quaero:** global search for applications, files, folders, and settings.
- **Aurea Store:** the official graphical application store.
- **Aurea Update:** system updates for AureaOS components.
- **Aurea Time:** system backup and restore, from individual files through the full system.

The scope and implementation of these components remain under development. Their inclusion describes the current Roma 1.0 product direction, not completed functionality.

### Application and Software Source Policy

The current AureaOS image uses the Fedora-provided software foundation and does not enable external application sources or bundle unrelated third-party end-user applications.

AureaOS develops its own desktop and first-party applications. Where a capability is not yet implemented, the project will use only the system components and packages deliberately selected from the enabled Fedora repositories. External application stores, third-party Flatpak remotes, and unrelated application bundles are not part of the current image.

Aurea Store remains a future first-party AureaOS application. Its source policy and any future third-party application distribution model are undecided and must be explicitly designed, reviewed, and documented before being enabled.

## Technical Direction

AureaOS follows a modular architecture and aims to reuse established Linux infrastructure wherever it makes technical sense.

Its current technical direction includes:

- Fedora Linux 45, `x86_64`, using the enabled Fedora repositories as the package source for the current image.
- Btrfs as the selected default installed filesystem.
- Wayland-only desktop target (no X11 or XWayland compatibility layer planned).
- Rust as the implementation language for all first-party AureaOS desktop, shell, UI and system-application code, except a narrowly justified and documented exception.
- Smithay as the current Wayland compositor framework.
- Wayland protocols for desktop communication.
- Calloop for event-loop integration.
- libseat for session and device access management.
- DRM and Udev for graphics-device discovery and output lifecycle foundations.
- Smithay GLES2/EGL as the sole compositor rendering and presentation path; no software-renderer fallback is planned.
- PipeWire for multimedia infrastructure.
- NetworkManager for network management.
- systemd for system and service management.
- GRUB2 as the UEFI bootloader generated by KIWI NG, with the KIWI Live dracut module. Secure Boot is disabled for Roma 1.0. See [GRUB2 and dracut Live boot](docs/architecture/GRUB2-AND-DRACUT-BOOT.md).
- Separate update domains for Fedora base packages and AureaOS system components.
- No external application sources or third-party Flatpak remotes are enabled in the current image; future application distribution policy remains undecided.

AureaOS also owns its typography resources. The selected Noto Sans, Source Code Pro, Noto Color Emoji, Noto Sans Symbols 2 and Noto Sans Math files are retained in `aurea-human-interfaces/fonts/source/` with their upstream licenses. The Fedora image installs these repository-controlled files and fontconfig preferences directly from the source snapshot; Fedora supplies font discovery and rendering infrastructure, not the authority for AureaOS font selection or versions. See [AureaOS Typography Resources](aurea-human-interfaces/fonts/README.md).

The selected technologies do not imply that their complete integration is already implemented.

In particular, complete GLES2/EGL scene composition, physical scanout validation, complete display configuration, and the final bootable system image remain under development.

Aurea Time will own system backup and restore. Btrfs native snapshots are not the planned backup and restore workflow.

Open-source and proprietary third-party components may be considered, subject to technical, licensing, security, and distribution review.

## Local-first Desktop Services (Design Direction)

The long-term product goal is to preserve familiar desktop workflows rather than require people moving from Windows or macOS to relearn basic computing. Essential desktop functions must work locally without a mandatory cloud account. Each first-party desktop capability should eventually expose a documented, permission-controlled interface for compatible applications. System-wide spelling, autocorrection, personal dictionaries, and text substitutions are proposed capabilities, **not implemented services**. Optional account-based synchronization of contacts, calendars, mail, notes, and preferences is a later-stage idea, not a requirement for local desktop use.

External application sources are not enabled in the current image. If a third-party application distribution model is considered in a future release, compatibility with the Wayland-only, GLES2/EGL desktop must be evaluated application by application; no universal compatibility is assumed.

## Documentation

The repository includes documentation covering the project's vision, philosophy, architecture, technical direction, product experience, development roadmap, and design resources.

The main documentation files are:

- [Vision](VISION.md) — goals and intended user experience.
- [Philosophy](PHILOSOPHY.md) — project principles.
- [Product experience](PRODUCT_EXPERIENCE.md) — planned workflows and components.
- [Technology principles](TECHNOLOGY.md) — technical direction and selection criteria.
- [Project identity and terminology](docs/PROJECT-IDENTITY-AND-TERMINOLOGY.md) — explains first-party ownership, open-source licensing, local-first services, and the Wayland/GLES2-EGL compatibility trade-offs.
- [Roadmap](ROADMAP.md) — development status and priorities.
- [Development records](docs/development/README.md) — chronological engineering diary, verification results, known limitations, and next actions.
- [Documentazione in italiano](docs/it/README.md) — visione, filosofia, scelte tecnologiche, roadmap, interoperabilità e diario di bordo tradotti in italiano.
- [Application and Component Catalog](docs/product/APPLICATION-CATALOG.md) — authoritative inventory of first-party apps, tools, desktop components, services, and shared design resources.
- [Desktop Platform Architecture](docs/architecture/AUREAOS-DESKTOP-PLATFORM-ARCHITECTURE.md) — authoritative Fedora/AureaOS boundary, Rust-native desktop, GLES2/EGL renderer and Pixman fallback policy.
- [Initial architecture](docs/architecture/INITIAL-ARCHITECTURE.md) — system layers and open decisions.
- [Universal Desktop and Technology Strategy](docs/architecture/UNIVERSAL-DESKTOP-TECHNOLOGY-STRATEGY.md) — universal usability, accessibility, multimedia, productivity, technology maturity lanes, interoperability, and research policy.
- [Aurea Link and Aurea Share](docs/architecture/AUREA-LINK-SHARE.md) — local-first sharing between devices and the system-wide Share experience.
- [Aurea Share Online Integrations](docs/architecture/AUREA-SHARE-ONLINE-INTEGRATIONS.md) — provider APIs, OAuth, capability limits, security and service-specific adapters.
- [Minimum hardware requirements](docs/architecture/HARDWARE-REQUIREMENTS.md) — the vendor-neutral Roma 1.0 CPU, memory, GLES2/EGL, DRM/KMS, and GBM support floor.
- [GRUB2 and dracut Live boot](docs/architecture/GRUB2-AND-DRACUT-BOOT.md) — UEFI boot path, KIWI Live integration and validation gates.
- [Fedora base](docs/architecture/FEDORA-BASE.md) — Fedora 45 package and image architecture.
- [ISO factory](docs/development/ISO-FACTORY.md) — repeatable KIWI build, validation and recovery procedure.
- [ISO factory in Italian](docs/it/ISO-FACTORY.md) — procedura di build, validazione e ripresa.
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


## Current engineering checkpoint — 29 November 2026

AureaOS development remains focused on the native desktop and first-party applications. The Rust desktop composition root, Aurea Shell, and Smithay/DRM/GLES2-EGL compositor are evolving prototypes, not a finished graphical environment.

The ISO strategy has been reset to **Fedora Linux 45 + KIWI NG**. The new pipeline uses KIWI's two-phase `system prepare` / `system create` workflow, GRUB2, dracut's `dracut-kiwi-live` module and a SquashFS Live root with overlay. The Fedora profile compiles the AureaOS desktop inside the target root, configures the systemd/PAM session and validates the required runtime payload before creating the ISO.

A GitHub Actions build job now runs inside a privileged Fedora 45 container. Its first attempt installed the KIWI prerequisites but stopped before image preparation because Git rejected the runner-owned checkout as an unsafe directory inside the privileged container. The workflow has been corrected to add the checkout path to Git's safe-directory list; the next run must verify that fix and proceed through KIWI prepare/create.


The latest Fedora 45 run resolved the package repositories and entered the native Rust desktop build inside the KIWI root tree. It then stopped on an AVIF decoder call using an obsolete variable name (`_format`); that compile error has been corrected. The next run must confirm desktop compilation, finish the KIWI prepare/create phases and pass structural ISO validation.


No Fedora KIWI ISO, structural validation, QEMU boot or physical Ventoy boot is yet claimed successful. The old ISO candidates and workspaces remain preserved for reference. The next acceptance gates are a completed Fedora image build, structural validation, QEMU/OVMF boot and a physical Ventoy boot on the target Lenovo.

The installer, installed-disk partitioning, Btrfs deployment, update/recovery flows and final hardware support remain separate workstreams. The first immediate goal is a reliable Live ISO that reaches the AureaOS desktop; only then will the remaining pointer/input, DRM/KMS and GLES2/EGL hardware validation continue.


## Engineering rule — one file, one responsibility

AureaOS follows a strict single-responsibility source-file rule: **one file must have one clear reason to change**. A file may contain the cohesive types and operations required for that responsibility, but it must not become a general-purpose container for unrelated lifecycle, policy, rendering, protocol, device-management, or resource-cleanup work.

- Keep orchestration separate from implementation adapters.
- Keep physical KMS mode transitions separate from frame dispatch and logical Wayland publication.
- Keep artwork/resource preparation separate from output lifecycle and presentation.
- Give each module explicit ownership boundaries and narrow interfaces; do not split code into trivial files merely to reduce line counts.
- When a file accumulates a second independent reason to change, extract that responsibility into a named module before extending it further.

This rule is an architectural constraint for new code and refactoring, not a formatting preference.


## Desktop engineering checkpoint — 3 December 2026

The active desktop work has moved from abstract Dock/Launcher models into the Smithay GLES2/EGL output artwork path. The current source includes a full-width floating Dock plate, the oversized Aurea launcher mark, a compositor-owned Launcher panel opened through the shared shell/compositor state, theme-dependent Dock/Launcher material, and output-local panel placement anchored to the mark and extending to the right. The Launcher uses the same 12 logical-pixel corner radius as the Dock; its shadow is offset without expanding that radius. The current material follows the Windows 11 continuity palette: neutral Light `#F3F3F3`, neutral Dark `#202020`, 78% base opacity, with a subtle theme-aware edge.

The Dock is a single continuous bar spanning the full display width and floating above the desktop with a bottom inset. Its Aurea mark sits at the left. The Launcher is attached to that mark, floats above the Dock and opens only toward the right; it is never centered on the display. Current source geometry is 50% of logical output width (maximum 1280 px) and 65% of logical output height (maximum 720 px), with the left edge fixed during the opening animation.

The Launcher now includes a source implementation of three labeled power controls at the lower-right: Spegni, Riavvia and Standby. Pointer hit-testing sends semantic actions to Aurea Shell, which requests poweroff/reboot/suspend through systemd using `systemctl --no-block`. Microsoft Fluent Power and Arrow Clockwise symbols are used; Standby uses the Power glyph with its own label because the curated Fluent subset has no dedicated computer-suspend icon. The artwork is generated into bounded RGBA assets and installed by the Fedora image definition. This has not yet passed grouped build/test/CI or physical interaction validation.

The Launcher now renders a static search-field surface and the section headings “Preferiti” and “Tutte le applicazioni” over its approved Colosseum artwork. These are presentation scaffolding only: search does not accept input, there are no application entries or Quaero results, and keyboard focus/navigation and complete content hit-testing are not implemented. The lower-right power controls have source-level pointer-to-Shell wiring, but still require ISO and physical interaction validation. Dock quick-launch entries, running-application indicators/previews, system status and Quick Settings are not yet a complete visible/interactive Dock. Intelligent/Auto-hide behavior and live service state still require end-to-end integration.

The approved Launcher motion now has a source implementation: a shared monotonic transition controller samples eased progress, reversals begin from the currently sampled position, the GLES artwork applies opacity and subtle scale while remaining anchored to the Aurea mark, and the Calloop loop requests frames at its 16 ms animation cadence while the transition is active. This is source-level integration only; grouped rustfmt, Cargo build/tests, CI and physical-display validation are still pending.

Recent source commits: `01a2388` Launcher geometry anchored to the Aurea mark; `bcdc24c` Dock/mark stacking above the Launcher; `14a8cb9` shared Light/Dark material; `f1f1cef` material tests; `48380fa` wider panel and offset shadow; `3c6c65f` Dark material aligned with Dock tokens; `442f419` shadow curvature aligned with the Dock. These changes have **not** been followed by a grouped formatting check, Cargo build/tests, or a new CI run in this work block. No physical screenshot, monitor validation, ISO build, or boot is claimed.

Immediate delivery sequence: complete a current Fedora 45 KIWI prepare/create and structural validation, then boot that exact ISO on the target Lenovo and verify the desktop, wallpaper and pointer. Do not treat Quaero, Fides or other first-party applications as missing prerequisites for this milestone: they are planned products and are not yet developed. After the demonstrable base desktop is accepted, continue with Launcher input/focus, real application discovery and the Dock's remaining sections. Keep the existing Fedora 45 / Wayland / Smithay GLES2-EGL architecture and distinguish source integration from runtime verification.
