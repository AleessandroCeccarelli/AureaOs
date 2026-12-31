<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

<p align="center">
  <img src="Aurea-Design/brand/presentation/aureaos-social-preview.jpg" alt="AureaOS — a golden A inspired by the Colosseum" width="800">
</p>

# AureaOS

**Take the simplicity people love in operating systems, and shape it to fit Linux.**

> **SYSTEM UPDATE POLICY — AUREA UPDATE ONLY**  
> **Do not run `sudo dnf update` or `sudo dnf upgrade` on an installed AureaOS system.** Direct Fedora/DNF system updates bypass AureaOS compatibility qualification and are unsupported; they may break the desktop or system. AureaOS cannot guarantee the stability of a system modified outside the official updater. Read the [AureaOS Update Policy](docs/architecture/UPDATE-POLICY.md).  
> **Important:** this policy is adopted, but runtime enforcement is still a release requirement and is not yet implemented merely by this notice.

> **[The human–AI partnership behind AureaOS](AUREAOS_HUMAN_AI_PARTNERSHIP.md)** — a small record of the human vision and AI-assisted work that are helping turn this project from ideas into code.

AureaOS is a Linux distribution project built on Fedora Linux 45 for `x86_64`. Its first release is **AureaOS Roma 1.0**.

AureaOS aims to make Linux feel natural, coherent, and designed to respect users. Fedora Linux 45 provides the kernel, drivers, firmware, services, package ecosystem and maintained system infrastructure. AureaOS develops its own Rust desktop environment, UI toolkit, system integration, visual identity and first-party applications. The desktop is not based on GNOME, KDE Plasma, Xfce or another desktop environment.

AureaOS is an independently branded Fedora-derived distribution. It is not an official Fedora Spin or Fedora Remix and is not affiliated with or endorsed by the Fedora Project or Red Hat. Fedora names and marks are used only to identify the upstream software foundation; the shipped product identity and artwork are AureaOS-owned.

## Project Status

**Latest CI result recorded (4 December 2026; not a verification of the current `main` head):** [Run 47328768897](https://github.com/AleessandroCeccarelli/AureaOs/actions/runs/47328768897) passed all four jobs on commit `9c71839c4fd82d2fac84e8f2348053c8d2be449b`, including Rust formatting, dependency audit, Fedora 45 native media/desktop compatibility and Fedora 45 workspace/DRM+GLES checks. The enabled tty2 recovery getty and its target linkage are now explicitly checked by the ISO validator; that follow-up, including a ShellCheck quoting correction discovered in the first attempt, is under CI in [run 47344433370](https://github.com/AleessandroCeccarelli/AureaOs/actions/runs/47344433370). The desktop service fails visibly without automatic compositor restart loops. This still does not prove a built or booted ISO. CI success does not prove KIWI ISO creation, structural validation, QEMU boot or Lenovo hardware operation.

The project has moved beyond the initial bootstrap. During the 7–8 December hardware work, the AureaOS desktop was reported running on the Lenovo: the screen was stable without visible flicker, the Launcher opened through its keyboard entry points, the Super key worked, and the contextual menu appeared. This is a meaningful physical-hardware milestone, but it is not evidence that every desktop interaction is complete. Remaining observations include non-functional contextual-menu actions, Launcher interaction/visual refinements, touchpad single-tap behavior, Dock completion, and further window/tiling validation. Treat the user's observed desktop session as a verified milestone; do not generalize it into a claim that the full desktop or release image is finished.

The project has progressed beyond its initial bootstrap stage. Its first system components are being developed as independent, modular Rust projects.

The Rust workspace is grouped by responsibility: shared APIs live in `Aurea-APIs/`, the desktop Shell in `Aurea-Shell/`, the Wayland compositor in `Aurea-Platform/`, Aurea Terminal in `Aurea-Terminal/`, while the desktop composition root and supporting desktop crates remain in `components/`. Aurea Terminal is developed in a separate set of focused crates, listed in its [application documentation](docs/apps/aurea-terminal/README.en.md):

- **`aurea-desktop`** — the desktop entry point and composition root. It wires the desktop components together to start the AureaOS session.
- **`aurea-shell`** — coordinates session lifecycle, events, compositor startup, and shutdown.
- **`aurea-desktop-api`** — provides shared contracts between desktop components.
- **`aurea-capture`** — provides the technology-independent capture request/session core, bounded frame worker and session inbox. A compositor-side GLES2/EGL offscreen screenshot adapter and synchronous readback prototype are present in source; active output-loop/session integration, portal/UI, PNG output, recording and PipeWire audio remain incomplete.
- **`aurea-compositor`** — implements the AureaOS Wayland compositor and its DRM/KMS and GLES2/EGL presentation integration; complete window management, input behavior, output lifecycle and broader hardware validation remain in progress.
- **`aurea-media`** — owns bounded native media inspection and decoding adapters.
- **`aurea-human-interfaces`** — contains the first-party Rust UI primitives and accessible control contracts; the complete native component library remains under development.
- **`aurea-color`** — owns shared color types and color-management foundations.
- **`aurea-power-manager`** — provides the systemd-logind power-action integration used by the Shell.

The shell, compositor, API, and composition root are separate components with explicit responsibilities. The desktop has been demonstrated on the target Lenovo, while complete interaction coverage, window management, settings, first-party application integration and release qualification remain in progress.

AURORA defines the AureaOS-owned service and adapter boundaries. Fedora/Linux and maintained platform components provide kernel drivers, firmware, Mesa, libinput, udev, libseat and low-level device mechanisms. AureaOS owns compositor behavior, scene composition, desktop policy, service lifecycle and public contracts; it must not maintain a parallel GPU/DRM hardware stack.

AureaOS is an actively developing graphical desktop. The desktop was observed running on physical Lenovo hardware during the December 7–8 session. This verifies a visible session on that machine, not every output mode, GPU, input device or release artifact. Remaining engineering work includes:

- Broader DRM/KMS output lifecycle and recovery validation beyond the tested Lenovo session.
- Correct touchpad single-tap behavior and complete keyboard, pointer, touch and gesture coverage.
- Contextual-menu action dispatch and Launcher interaction/design completion.
- Dock sections, visibility policy and full window-management/tiling interactions.
- Complete Settings workflows, shared Human Interfaces controls and first-party application integration.
- Repeatable KIWI image creation and structural validation tied to the exact source commit and tested ISO.

The current engineering priorities are to stabilize the boot/session chain, finish the desktop interaction fundamentals, and complete Aurea Terminal as a first-party application. KIWI build/validation status must be recorded separately from physical desktop observations; do not treat CI success as proof of a bootable ISO.

Visual tokens, themes, icons, illustrations and wallpapers are present as design assets. The desktop itself has been demonstrated on Lenovo hardware; these assets alone do not prove that the shared application toolkit or every application surface is complete.

## AureaOS — Our Technological Ambition

**We must not chase twenty years of other systems' history. We must build the next twenty years of AureaOS.**

AureaOS is free to define its own architecture, engineering standards and technological direction. We will not preserve an external dependency, framework or inherited design constraint merely because it is established or widely used. When a component obstructs the goals, security, performance or maintainability of AureaOS, we will evaluate it rigorously and, when justified, replace it with technology designed and owned by the project.

We choose modern tools and technologies, build native services where they give us meaningful control, and pursue capabilities that other desktops may not yet offer. Compatibility protocols and external standards are tools for interoperability—not authorities over AureaOS's internal architecture. We define our own standards for our own system.

Ambition must be matched by engineering discipline: modular ownership, explicit contracts, security, reliability, performance and long-term maintainability. Hardware realities and protocol requirements must be addressed deliberately, not ignored. The goal is not to imitate an existing desktop or inherit its limits. The goal is to build a coherent, modern operating system whose architecture serves the AureaOS vision.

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
- AURORA-owned Wayland compositor and platform-service architecture.
- Wayland protocols for desktop communication.
- Calloop for event-loop integration.
- libseat for session and device access management.
- DRM and Udev for graphics-device discovery and output lifecycle foundations.
- OpenGL ES 2 through EGL as the selected hardware rendering and presentation path; no software-renderer fallback is planned.
- PipeWire for multimedia infrastructure.
- NetworkManager for network management.
- systemd for system and service management.
- GRUB2 as the UEFI bootloader generated by KIWI NG, with the KIWI Live dracut module. Secure Boot is disabled for Roma 1.0. See [GRUB2 and dracut Live boot](docs/architecture/GRUB2-AND-DRACUT-BOOT.md).
- Separate update domains for Fedora base packages and AureaOS system components.
- No external application sources or third-party Flatpak remotes are enabled in the current image; future application distribution policy remains undecided.

AureaOS owns and ships its complete selected typography stack, including Noto Sans, Noto Color Emoji, Noto Sans Symbols 2, Noto Sans Math and Source Code Pro, from `Aurea-Design/fonts/source/` with upstream licenses. Fedora supplies fontconfig/FreeType infrastructure only. See [AureaOS Typography Resources](Aurea-Design/fonts/README.md).

The selected technologies do not imply that their complete integration is already implemented.

In particular, complete GLES2/EGL scene composition, physical scanout validation, complete display configuration, and the final bootable system image remain under development.

Aurea Time will own system backup and restore. Btrfs native snapshots are not the planned backup and restore workflow.

Open-source and proprietary third-party components may be considered, subject to technical, licensing, security, and distribution review.

## Local-first Desktop Services (Design Direction)

The long-term product goal is to preserve familiar desktop workflows rather than require people moving from Windows or macOS to relearn basic computing. Essential desktop functions must work locally without a mandatory cloud account. Each first-party desktop capability should eventually expose a documented, permission-controlled interface for compatible applications. System-wide spelling, autocorrection, personal dictionaries, and text substitutions are proposed capabilities, **not implemented services**. Optional account-based synchronization of contacts, calendars, mail, notes, and preferences is a later-stage idea, not a requirement for local desktop use.

External application sources are not enabled in the current image. If a third-party application distribution model is considered in a future release, compatibility with the Wayland-only, GLES2/EGL desktop must be evaluated application by application; no universal compatibility is assumed.

## Shared Application Platform and Developer APIs

AureaOS treats notifications, appearance, accessibility, window/workspace integration, credentials, file access and device permissions as shared platform experiences. First-party and third-party applications are expected to integrate through documented AureaOS APIs rather than create competing system behavior. The existing `aurea-desktop-api` crate is the source of shared Rust contracts; its `application` module establishes versioned application identity, capability declarations and manifest validation. This is an API foundation, not yet a released third-party SDK: the D-Bus service implementation, authenticated application identity, permission broker, installer integration and concrete service providers remain under development. The shared API now also defines notification-center policy, window-management requests and mediated WebAuthn/passkey assertion contracts. See [Application API Architecture](docs/architecture/AUREAOS-APPLICATION-API-ARCHITECTURE.md) and [Application Developer Guide](docs/development/APP-DEVELOPER-GUIDE.md) and [D-Bus Service Interfaces](docs/architecture/AUREAOS-DBUS-SERVICE-INTERFACES.md).

## Documentation

The repository includes documentation covering the project's vision, philosophy, architecture, technical direction, product experience, development roadmap, and design resources.

The main documentation files are:

- [Vision](VISION.md) — goals and intended user experience.
- [Philosophy](PHILOSOPHY.md) — project principles.
- [Product experience](PRODUCT_EXPERIENCE.md) — planned workflows and components.
- [Technology principles](TECHNOLOGY.md) — technical direction and selection criteria.
- [Project identity and terminology](docs/PROJECT-IDENTITY-AND-TERMINOLOGY.md) — explains first-party ownership, open-source licensing, local-first services, and the Wayland/GLES2-EGL compatibility trade-offs.
- [Roadmap](ROADMAP.md) — development status and priorities.
- [Development procedures](docs/development/README.md) — operational procedures, verification records, known limitations, and current next actions.
- [Documentazione in italiano](docs/it/README.md) — visione, filosofia, scelte tecnologiche, roadmap e interoperabilità.
- [Application and Component Catalog](docs/product/APPLICATION-CATALOG.md) — authoritative inventory of first-party apps, tools, desktop components, services, and shared design resources.
- [Privacy & Security Access Control](docs/architecture/AUREAOS-PRIVACY-SECURITY-ACCESS-CONTROL.md) — unified permission center, modular providers, application/device grants, consent, revocation and enforcement boundaries.
- [Application API Architecture](docs/architecture/AUREAOS-APPLICATION-API-ARCHITECTURE.md) — shared system experiences, application contracts, permissions and API compatibility.
- [Application Developer Guide](docs/development/APP-DEVELOPER-GUIDE.md) — integration rules and the current application API foundation.
- [Desktop Platform Architecture](docs/architecture/AUREAOS-DESKTOP-PLATFORM-ARCHITECTURE.md) — authoritative Fedora/AureaOS boundary, AURORA service architecture and selected GLES2/EGL rendering path; no software-renderer fallback.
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


## Historical engineering checkpoint — 4 December 2026

The following diagnostic notes describe the state before the December 7–8 Lenovo desktop session. Their statements that no desktop was visible or no physical desktop boot had succeeded are superseded by the current Project Status section above. They remain useful as historical evidence for the earlier image and source snapshot.

AureaOS Roma 1.0 is a Fedora Linux 45-based native Wayland desktop prototype. The repository contains a KIWI Live image definition, Fedora root configuration hook, native Rust desktop, systemd/PAM session integration, runtime asset generation and a structural ISO validator. The image profile uses Fedora's official Fedora 45 and updates repositories only; Flatpak is present as Fedora infrastructure but no third-party remotes are configured. Quaero, Fides, global search and the application catalog are planned work and are not prerequisites for the initial demonstrable desktop.

The source-level boot chain is configured as KIWI UEFI Live → GRUB2/dracut-kiwi-live → systemd `aurea-desktop.service` on tty1 → dedicated `aurea` PAM/logind session → `aurea-live-session` → `aurea-desktop`. The current graphics integration uses GLES2/EGL with GBM/DRM/KMS; no X11, XWayland, Vulkan or software-renderer fallback is part of the target.

The latest verified compiled desktop source commit is `ac146624a1c86d6759c88bb310f95825689bf355`, which passed all four jobs in CI run [47324276950](https://github.com/AleessandroCeccarelli/AureaOs/actions/runs/47324276950). That run validates Rust formatting, dependency audit, Fedora 45 native media/desktop compatibility, workspace build/tests and DRM/GLES checks. It did not build an ISO or boot hardware.

The production ISO coordinator's main-only guard passed all four CI jobs in run [47321616679](https://github.com/AleessandroCeccarelli/AureaOs/actions/runs/47321616679). The subsequent validator hardening (checking the dedicated desktop account and `multi-user.target`) passed all four jobs in [run 47321678952](https://github.com/AleessandroCeccarelli/AureaOs/actions/runs/47321678952).

**No current KIWI ISO has yet been accepted, and no successful QEMU or physical Lenovo boot is recorded.** Earlier failed candidates are historical and must not be mistaken for the current source. The next acceptance gates are a clean native build on the Fedora 45 laptop, structural validation, direct UEFI USB boot of that exact checksum-verified ISO on the Lenovo, and visual/input checks for desktop wallpaper, cursor, Dock and Launcher. The production ISO remains intended for the laptop's `~/Documenti` folder, not GitHub.


**Universal graphics hardware policy:** the Fedora 45 Live image explicitly includes `kernel-modules` and Fedora's split `amd-gpu-firmware`, `intel-gpu-firmware` and `nvidia-gpu-firmware` packages. The image must not select a GPU driver based on the development laptop; Fedora's kernel/udev bind the available in-tree driver (including legacy `radeon`) at runtime. The boot diagnostic reports `amdgpu`, `radeon`, `i915`, `xe` and `nouveau`. This package-set change is source-reviewed but has not yet been built or boot-verified.

## Engineering checkpoint — 6 December 2026

The current release investigation has made the boot-session path more explicit:

- `aurea-desktop.service` is ordered after `systemd-udev-trigger.service` as well as systemd-logind.
- `aurea-live-session` waits up to 20 seconds for a DRM card, then allows up to 5 seconds for the udev event queue to settle before starting the desktop. It records the relevant udev properties of discovered DRM cards in the journal and fails visibly if either bounded wait fails. The compositor now logs its startup checkpoints: discovered DRM inventory, devices acquired through libseat, GBM initialization, GLES2/EGL renderer initialization, and active KMS presenters. These diagnostics identify the last completed stage; they do not prove that the target GPU or physical scanout works on every machine.
- `tools/iso/validate-live-image.sh` is the production structural validator. `tools/iso/build-live-iso.sh` now invokes it after KIWI image creation and before publishing the candidate, checksum, manifest or stable `AureaOS.iso` alias. The validator is outside any test directory and is an image-integrity gate, not a source test suite.
- `.github/workflows/iso-build.yml` is manual-only for remote diagnostics, read-only, and no longer pushes a regenerated Cargo.lock to `main`. The production ISO remains a native Fedora 45 build saved to `~/Documenti`.

The available QEMU evidence is not sufficient to identify the final runtime failure. One earlier log showed `aurea-desktop.service` starting while the live-session wrapper waited for DRM; another openQA run reached the AureaOS release banner and kernel login stage but timed out waiting for the desktop-service start message. No complete boot journal, udev properties, libseat error or DRM/EGL failure trace is available from those runs. A source-level service start is not proof of a visible desktop.

**Historical acceptance status (4 December 2026):** at the time of this checkpoint, no current KIWI build, structural validation result, successful QEMU desktop session or physical Lenovo desktop boot had been observed. The new udev ordering and structural validation gate are committed on `main`, but their runtime effect remains unverified. A source scan also found and removed two stray module-scope semicolons in `Aurea-Platform/aurea-compositor/src/server/udev_events.rs`; no Rust build was run afterward, so compilation remains unconfirmed. Do not claim the ISO or desktop is ready until the exact generated image reaches the visible AureaOS desktop with a working pointer.

## Engineering rule — one file, one responsibility

AureaOS follows a strict single-responsibility source-file rule: **one file must have one clear reason to change**. A file may contain the cohesive types and operations required for that responsibility, but it must not become a general-purpose container for unrelated lifecycle, policy, rendering, protocol, device-management, or resource-cleanup work.

- Keep orchestration separate from implementation adapters.
- Keep physical KMS mode transitions separate from frame dispatch and logical Wayland publication.
- Keep artwork/resource preparation separate from output lifecycle and presentation.
- Give each module explicit ownership boundaries and narrow interfaces; do not split code into trivial files merely to reduce line counts.
- When a file accumulates a second independent reason to change, extract that responsibility into a named module before extending it further.

This rule is an architectural constraint for new code and refactoring, not a formatting preference.


## Historical desktop engineering checkpoint — 4 December 2026

The following checkpoint is retained as a historical record. Its statements about the desktop not yet being visible and the delivery deadline are superseded by the December 7–8 hardware observations and the current roadmap.

The active desktop source includes the full-width floating Dock plate, Aurea launcher mark, Launcher panel attached to the mark and extending rightward, theme-aware materials, 12 logical-pixel shared corner radius, offset shadow and approved Colosseum PNG Launcher artwork. The Launcher search placeholder and section headings are now rendered from the active locale catalog, alongside localized Overview, App Exposé, Snap Layouts, context-menu and power surfaces. These remain visual scaffolding only: there is no search input handling, Quaero integration, app grid, favorites or real application discovery.

The Launcher power controls (Spegni, Riavvia, Standby) have source-level pointer hit testing and semantic Shell actions routed through the systemd/logind adapter. They still require ISO and physical interaction validation. The agreed quick-link column — Settings at the bottom, Quaero above it, Fides at the top — is a design decision, not an implemented feature. Quaero and Fides are intentionally not developed yet.

The active compositor output path composes wallpaper, Wayland surfaces, native pointer, context menu and desktop artwork. The exact visual result and physical pointer behavior remain unverified until the current ISO boots on the Lenovo. Dock app sections, complete window management, keyboard navigation/focus, Quick Settings, full Settings workflows and application launching remain incomplete.

**Historical delivery priority (4 December 2026):** produce a structurally validated Fedora 45 Live ISO and demonstrate it on the target Lenovo. This priority was subsequently updated after the desktop became visible on hardware. Branch policy and current priorities are documented in the Development Workflow and Roadmap.

## Live hardware investigation — 6 December 2026

A physical boot of an earlier AureaOS Live ISO on the Lenovo AMD Stoney system exposed missing firmware at runtime: the kernel reported failures loading `amdgpu/stoney_sdma.bin` and `amdgpu/stoney_vce.bin`, followed by `Fatal error during GPU init`. The same boot also reported missing `rtw88/rtw8821c_fw.bin` for the Realtek wireless adapter. Fedora XFCE Live on the same laptop initialized the AMD GPU successfully, so AureaOS must use Fedora's packaged firmware rather than a laptop-specific driver or a custom driver stack.

The current `main` image definition already included Fedora's split AMD, Intel and NVIDIA GPU firmware packages. The image definition has now been expanded to include Fedora's common CPU microcode, Wi-Fi, Bluetooth, audio and SoC firmware splits, including `realtek-firmware`. The KIWI configuration hook now requires these packages and checks that their firmware payloads are present in the target root. Changes are source-level only: no new KIWI build, ISO inspection or successful physical boot has yet been performed. The photographed GRUB command line also contains `console=ttyS0,115200n8`, while the current `tools/iso/fedora/config.xml` specifies only `console=tty0`; this is further evidence that the photographed ISO may predate the current boot configuration or contain injected boot arguments. The exact commit used to create it has not been established, so do not assume it contains the current `main` image definition.

The same boot log showed a PAM credential failure involving `aurea-recovery`. This remains a separate session/recovery-account issue to investigate after confirming the firmware payloads and repeating the boot with a freshly built ISO. Do not treat the firmware correction alone as proof that the graphical session or DRM/EGL presentation works.
