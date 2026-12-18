<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Application and Component Catalog

This document is the authoritative inventory of named first-party applications, desktop components, system tools, services, shared design resources, and selected third-party application categories in AureaOS.

It records product direction, technical foundations, and implementation status. Inclusion in this catalog does not mean that a component is complete or available to users.

## Platform and Status

AureaOS Roma 1.0 targets Fedora Linux 45, `amd64` (x86-64).

AureaOS is GUI-first and targets a Wayland-only desktop session, with no X11 or XWayland compatibility layer planned. The repository contains a Fedora 45 KIWI Live image profile, a native desktop build hook, package manifests, visual design resources, and a modular Rust workspace grouped by responsibility: shared APIs under `Aurea-APIs/`, the desktop Shell under `Aurea-Shell/`, the Wayland compositor under `Aurea-Platform/`, Aurea Terminal under `Aurea-Terminal/`, and the desktop composition root, media service, and native Human Interfaces crate under `components/`. The AureaOS desktop was observed running on physical Lenovo hardware during the December 7–8 session. This is a verified user-observed desktop milestone, not a blanket certification of the current image, every commit, all hardware, or release readiness.

AureaOS product requirements are universal: one desktop for children, older adults, first-time users, students, creative and office professionals, administrators and developers. Accessibility, multimedia and productivity are foundational requirements. See [Universal Desktop and Technology Strategy](../architecture/UNIVERSAL-DESKTOP-TECHNOLOGY-STRATEGY.md). This is product direction, not a statement that these capabilities are complete.

The desktop foundation is an implemented but incomplete prototype, and its visible session has been demonstrated on the Lenovo. The CI commit/run cited in this historical catalog entry predates the current `main` work and must not be presented as validation of later changes. Record KIWI build, structural validation, artifact checksum and hardware results separately for each exact image. Quaero and Fides remain planned applications. Aurea Terminal is now under active backend/runtime development; its user-facing application shell and full end-to-end integration are not yet established.

### Status Definitions

- **Implemented:** the described functionality exists in the repository.
- **Implemented prototype:** an initial working implementation exists, but the component is incomplete and not ready as a finished product.
- **Implemented foundation:** documentation, design resources, specifications, or other groundwork exists; the complete component is not implemented.
- **Planned:** included in the current product direction. Roma 1.0 priority reflects current product direction, not a delivery commitment.
- **Candidate:** documented concept or possible future component whose scope or continued use is not confirmed.
- **Undecided:** no settled product or technical choice is documented.

Rust is the primary programming language for AureaOS-developed applications and components where appropriate. A non-Rust choice requires a documented technical reason. This is not a requirement for third-party software, visual assets, or web styling such as CSS.

OpenGL ES 2 through EGL using Smithay is the exclusive compositor graphics path. Its complete rendering and physical presentation pipeline still requires hardware validation.

No native UI toolkit has been selected. System-wide spellcheck/autocorrect, a personal dictionary, local-first desktop services and optional future account synchronization are design directions, not implemented components. The current `aurea-desktop-api` crate defines shared contracts between desktop crates and now includes an initial application-facing module for API versions, application IDs, capability declarations and manifest validation. It is not yet a stable public application SDK, IPC transport or complete permission broker. See [Application API Architecture](../architecture/AUREAOS-APPLICATION-API-ARCHITECTURE.md).

## Catalog

| Name | Category | Name origin | Purpose | Status | Programming language | Technology / toolkit | UI integration |
|---|---|---|---|---|---|---|---|
| **Aurea Desktop** | Desktop/UI component | Project name; a specific etymology is not recorded. | Complete desktop experience, including shell, window management, system interface, and everyday desktop interactions. | Implemented foundation: initial shell and compositor components exist. Complete desktop UI and interactions remain planned; Roma 1.0 direction. | Rust primary; justified exceptions may be considered. | Wayland-first. Smithay is used by the current compositor prototype. OpenGL ES through EGL is the exclusive rendering path. Native UI toolkit remains undecided. | Shared AureaOS Human Interfaces contract; light/dark themes, typography, keyboard and accessibility support. |
| **Aurea Desktop (`aurea-desktop`)** | Desktop composition component | Descriptive project name. | Desktop entry point and composition root that wires the shell and compositor components together. | Implemented and integrated foundation: the composition root wires the Shell and compositor into the native session; the desktop was observed visible on the target Lenovo on 7–8 December 2026. This is not a claim that the complete desktop interaction set or release image is finished. | Rust. | Workspace crate under `components/aurea-desktop`; depends on the shell and compositor crates. | No finished desktop UI. |
| **Aurea Media** (`aurea-media`) | Media service/library | Descriptive project name. | Provide bounded, backend-independent image APIs and shared multimedia capability/pipeline contracts for first-party applications. | Implemented foundation: bounded static-image decoding exists. General audio/video playback, encoding, editing and PipeWire integration are not implemented. | Rust primary; isolated native FFI and maintained system multimedia libraries may be used behind private adapters. | The image selects GStreamer Base, Good and Ugly Free plugins plus PipeWire/WirePlumber audio routing; application GStreamer pipelines remain future work. FFmpeg is not selected or installed. No graphics-device ownership. | No direct UI; consumed by desktop components and first-party applications. See [Aurea Media Service](../architecture/AUREA-MEDIA-SERVICE.md). |
| **Aurea Link** (proposed) | Cross-device transfer service | Descriptive project name. | Pair AureaOS with phones and other desktops; discover peers and securely transfer files, media, links and text over the local network. | Product/architecture proposal only; no crate, protocol adapter or companion app exists. Initial interoperability candidate: LocalSend Protocol v2.x, subject to protocol, license, security and Fedora review. | Rust core; thin native mobile integration may use platform-specific code. | Proposed small libraries and session-scoped network listeners; no always-on monolithic daemon. | Integrated into Fides and Aurea Share; future Android Sharesheet and iOS Share Extension companion. | 
| **Aurea Share** (proposed) | Desktop sharing UX / destination registry | Descriptive project name. | Provide a consistent Share action that hands selected content to Aurea Link devices, official online-service APIs, supported share/deep links or registered desktop applications such as Telegram/WhatsApp. | Product/architecture proposal only; no share sheet or app adapters implemented. | Rust primary. | Aurea Human Interfaces, explicit desktop/app adapters and XDG file-access portals; FileChooser is not itself a share portal. | Fides, first-party media/document apps and registered share destinations. |
| **Aurea Shell (`aurea-shell`)** | Desktop/session component | Descriptive project name. | Coordinate desktop session lifecycle, start and coordinate the compositor, and handle session-level events and shutdown. | Implemented prototype with session/event coordination, modular Dock state (appearance, visibility, layout, motion, sections, quick launch, running apps, status, Quick Settings and previews), Launcher open/query state, and Shell→compositor Launcher visibility publication. Initial Dock/Launcher GLES artwork, a static Launcher search surface, section headings and lower-right power controls are composed by the Smithay output path. The search field is presentation-only; no Quaero service or app entries exist. This is not a complete graphical shell: focus/navigation, application activation, complete Dock sections/interactions, service-backed status/Quick Settings and end-to-end visibility behavior remain incomplete. The desktop was observed visible on the target Lenovo on 7–8 December 2026, but that observation does not certify the current `main` revision's complete interaction set or a checksum-identified ISO. CI evidence for the current `main` commit must be recorded separately. | Rust. | Separate Rust workspace component; event-driven lifecycle coordination and shared desktop API contracts. | Dock/Launcher design and runtime work follow AureaOS Human Interfaces; no finished graphical shell UI yet. |
| **Aurea Capture (`aurea-capture`)** | Capture service core | Descriptive project name. | Coordinate screenshot and screen-recording requests, source selection metadata, and capture-session lifecycle independently from compositor and media backends. | Implemented foundation: backend-independent request/session contracts, independent source grants, validated RGBA8/BGRA8 frame data, and a non-blocking frame queue bounded by frame count and bytes. Unit tests are defined; CI execution is pending. No screen pixels, audio, files, portal backend or recording pipeline are captured yet. | Rust. | Small standalone workspace crate with no platform/media dependencies; compositor, PipeWire, portal and encoder adapters remain separate planned integrations. | Shell-owned source picker and persistent recording controls are planned. |
| **Aurea Compositor (`aurea-compositor`)** | Desktop/Wayland component | Descriptive project name. | Provide the Wayland server, surface and output lifecycle, and compositor responsibilities. | Implemented prototype. Initial Wayland server, XDG shell integration, toplevel tracking, DRM device lifecycle, output management, Wayland output publication, GLES2/EGL presentation path, transactional fixed-mode KMS staging, and initial display-manager bridge are present. Enable/disable transactions, complete desktop rendering, physical hardware certification, complete input handling, and complete window management remain incomplete. | Rust. | Smithay 0.7, Calloop, libseat, Udev, Linux DRM interfaces, and OpenGL ES through EGL as the exclusive accelerated rendering path. | Wayland protocol foundation. No finished desktop interface. |
| **AureaOS Human Interfaces** (also called “Aurea Human Interfaces” in an earlier roadmap) | Library | Descriptive project name; no separate etymology is recorded. | Shared design system and, in future, reusable UI components for first-party applications. | Implemented foundation: design specifications, CSS theme tokens, and visual resources exist. Shared native component library is planned, not implemented. | Rust primary for a future native library; CSS is used for existing web theme tokens. | `Aurea-Design/design-system/tokens/index.css` is the source of truth for design tokens. Light and dark CSS themes are provided. Native toolkit and component-library implementation remain undecided. | Defines the shared contract in [Human Interfaces](../human-interfaces/README.md). |
| **Aurea Desktop API** (`aurea-desktop-api`) | Desktop library | Descriptive project name. | Shared contracts used by AureaOS desktop components to communicate across explicit boundaries. | Implemented foundation: the crate provides desktop-component contracts and initial application-facing version, identity, manifest, capability, permission-decision and service-intent types. The contracts are evolving and remain an internal workspace foundation; no stable external SDK, production IPC transport or complete permission broker is released. | Rust. | Workspace crate under `Aurea-APIs/aurea-desktop-api`; contracts should remain independent of shell and compositor implementation details. | No user interface. It defines component contracts, not graphical behavior. |
| **Aurea Terminal** | System application / developer tool | Descriptive project name. | Native terminal emulator for interactive user-shell sessions, alongside Aurea Diagnostics for guided system inspection and report collection. | Implemented and unit-tested on `main` (not integrated end to end, not verified on AureaOS): PTY/session runtime, VT/screen model, bounded scrollback, selection/export, search, completion, tabs, preferences model and a native Wayland application with themed chrome, menus, command palette, find, preferences panel, HiDPI, links, prompt navigation and cursor styles; Clipboard use is only the standard Wayland client path. Open: menu publication to the Shell, localization, persistent preferences, host-connected appearance and notification providers, graphical diagnostics center and verification on a real session. A read-only CLI diagnostic collector (`aurea-diagnose`) exists separately. | Rust primary. | PTY-backed terminal emulator, configured user shell, systemd/journal/udev/DRM diagnostic adapters; no private shell implementation and no GUI root process. | Aurea Human Interfaces; multiple tabs, accessible keyboard navigation, font scaling, selection/copy/paste, system theme. See [Aurea Terminal and Diagnostics](../architecture/AUREA-TERMINAL-AND-DIAGNOSTICS.md). |\n| **Quaero** | System application | Latin *quaerō*, “I seek” or “I search,” from *quaerere* ([Lewis & Short via Logeion](https://logeion.org/quaero)). | Global search for applications, files, folders, settings, and supported system actions. | Planned; Roma 1.0 direction. | Rust primary; justified exceptions may be considered. | Search/indexing backend and UI toolkit are undecided. | Shared design tokens, light/dark themes, typography direction, keyboard-first navigation, visible focus, and accessible results. |
| **Fides** | System application | Latin *fidēs*, “faith,” “trust,” or “confidence” ([Lewis & Short via Scaife ATLAS](https://atlas.perseus.tufts.edu/dictionaries/entry/urn%3Acite2%3Ascaife-viewer%3Adictionary-entries.atlas_v1%3Alat.ls.perseus-eng2-n18127/)). | File manager for common local and supported remote file workflows. | Planned; Roma 1.0 direction. | Rust primary; justified exceptions may be considered. | File, archive, and preview infrastructure and UI toolkit are undecided. | Shared design tokens and themes; accessible file navigation, keyboard operation, focus states, and plain-language errors. |
| **Aurea Wallet** | System application and security-critical component | Project name; a specific etymology is not recorded. | First-party credential and payment-card manager. Stores and manages passwords, passkeys, and payment-card data through a dedicated encrypted credential vault. It is a mandatory component of AureaOS Roma 1.0. | Planned; mandatory Roma 1.0 release requirement. AureaOS Roma 1.0 will not be released without a functioning Aurea Wallet that has passed security validation. | Rust primary; security-driven exceptions require documented justification. | A dedicated credential service and encrypted Aurea Secure Vault are the target architecture. TPM 2.0 and other hardware-backed facilities are under evaluation; Secure Boot and platform-integrity policy require separate system-level decisions. No final cryptographic stack or IPC protocol has been selected. Detailed architecture is documented in [Aurea Wallet Architecture](../architecture/AUREA-WALLET.md). | Must follow shared UI patterns and accessible consent/security messages. The UI must remain separate from the security service and must never directly control the credential vault or its master keys. |
| **Aurea Store** | System application | Project name; a specific etymology is not recorded. | Official AureaOS graphical application store for discovering, installing, launching, removing, and updating third-party applications. | Planned; Roma 1.0 direction. | Rust primary for AureaOS code; justified exceptions may be considered. | Future application-source integration is undecided. The current AureaOS image does not configure third-party remotes or bundle external end-user applications. Store backend, toolkit, trust/provenance presentation and source policy remain to be designed. | Shared themes, typography, terminology, keyboard navigation, permission explanations, and accessible status feedback. |
| **Aurea Update** | System application | Project name; a specific etymology is not recorded. | Graphical updates for AureaOS-specific system components. | Planned; Roma 1.0 direction. | Rust primary; justified exceptions may be considered. | Must use an update channel separate from the Fedora base. Mechanism, signing, compatibility, rollback, and toolkit are undecided. Any future external application updates would remain separate from Fedora base and AureaOS component updates; no external application update domain is enabled or approved. | Shared themes and components; accessible progress, errors, restart notices, and plain-language explanations. |
| **Aurea Time** | System application | Project name; a specific etymology is not recorded. | System backup and restore, from an individual file through the complete system, using compatible USB disks or network storage. | Planned; name and role confirmed, Roma 1.0 direction. | Rust primary; justified exceptions may be considered. | Btrfs is the planned default filesystem, without using its native snapshot workflow for backup or restore. Aurea Time owns those tasks; its backup format, scheduling, storage compatibility, integrity checks, and toolkit remain open. | Shared themes and typography; accessible backup/restore setup, clear destination and progress information, and plain-language recovery messages. |
| **Aurea Sans** | Library | Project typeface name; a specific linguistic origin is not recorded. | Intended primary typeface and typography identity for AureaOS interfaces. | Planned. Font files in the repository are source assets; the selected Aurea Sans family and final fallback stack are not confirmed. | Not applicable; typeface, not software. | Typeface selection, licensing, and fallback fonts are open decisions. | Primary typography direction across first-party UI; provide readable fallbacks, scalable text, and legible light/dark use. |
| **Sonus** | System application | Existing application note gives Latin *sonus*, “sound.” | Possible first-party audio player for local music and sound files; separate from Visio. | Candidate; name, scope and Roma 1.0 inclusion are not confirmed. | Rust primary if selected; justified exceptions may be considered. | Audio backend, codec policy within Fedora-provided packages, and UI toolkit are undecided. | If selected, use shared tokens/themes, typography direction, accessible playback controls, keyboard support, and consistent media terminology. |
| **Visio** | System application | Existing application note gives Latin *visiō*, “sight” or “vision.” | Default first-party video player for AureaOS. Plays video files only, including supported subtitles and audio tracks; it is not an audio/music player or a document viewer and must not open PDF, Word, spreadsheet, presentation or other office files. | Planned; Roma 1.0 product direction and default video-player role confirmed. Implementation is not yet present. | Rust primary; justified native multimedia integration may use maintained system libraries. | Use the Fedora-provided GStreamer playback stack and installed video codec/demuxer plugins. Discover actual runtime capabilities; do not assume or promise unsupported formats. | Native AureaOS application using shared Human Interfaces tokens, themes, typography, icons, surfaces and accessibility. Register video MIME types only; audio files belong to a separate future first-party audio application. Document and office formats are outside Visio's scope. |
| **Explora** | System application | Existing note gives Latin *explōrā* (“explore!”), from *explōrāre*; spelling and grammatical gloss should be verified. | Possible future AureaOS first-party web browser for everyday navigation. | Candidate; not part of the Roma 1.0 first-release application commitment. | Rust primary for AureaOS code if selected; browser engine may be third-party. | Browser engine/upstream and UI toolkit are undecided; evaluate existing engines and licensing. | If selected in a future release, use shared AureaOS chrome where practical, with keyboard/accessibility support and clear browser-specific terminology. |
| **Aurea Greeter** | Desktop/UI component | Project name; a specific etymology is not recorded. | Earlier roadmap name for graphical login and session entry. | Candidate from an earlier roadmap; current scope and name are unconfirmed. | Rust primary if implemented as AureaOS software. | Display manager/session integration and toolkit are undecided. | If retained, align with shared typography, themes, keyboard access, accessibility, and plain-language authentication messages. |
| **Printer management** | System tool | Functional name; not a branded product name. | Graphical setup, configuration, status, and queue management for supported printers. | Planned for Roma 1.0; no implementation. | Rust primary for AureaOS interface/tooling; justified exceptions may be considered. | CUPS and suitable Linux drivers are proposals to evaluate, not confirmed integration. | Integrate with system settings and shared UI patterns; expose only supported options and provide accessible status/errors. |
| **Scanner management** | System tool | Functional name; not a branded product name. | Discover supported scanners and provide a graphical scanning workflow. | Planned for Roma 1.0; no implementation. | Rust primary for AureaOS interface/tooling; justified exceptions may be considered. | SANE and compatible backends are proposals to evaluate; toolkit and scan application boundary are undecided. | Shared themes and controls; keyboard-accessible device selection, preview, progress, and errors. |
| **Resource Monitor** | System tool | Functional name; not a branded product name. | Show available system-resource activity and processes. | Planned for Roma 1.0; no implementation. | Rust primary; justified exceptions may be considered. | Telemetry sources, sampling, and UI toolkit are undecided; hardware metrics must be capability-dependent. | Shared themes, typography, accessible graphs/labels, keyboard navigation, and clear units. |
| **System-level passkeys** | Service | Descriptive capability name. | Explore consistent passkey use by compatible applications and services. | Candidate, exploratory/long-term; scope and support are undecided. | Rust primary for AureaOS components where appropriate. | Standards integration, storage, permissions, and recovery design are open decisions. | Shared accessible authentication/consent patterns and clear user-facing terminology; no implementation exists. |
| **Aurea Intelligence** | System service | Descriptive project name. | System-level AI orchestration shared by Quaero, desktop and authorized applications. Planned capabilities include ChatGPT conversation, dictation, selected-screen context, OCR, read-aloud, summaries, translation, rewriting and confirmed desktop actions. | Architecture contract documented; implementation and Roma 1.0 inclusion remain to be scheduled. | Rust primary for AureaOS integration; provider SDKs isolated in adapters. | ChatGPT-only orchestration for Roma through a private detachable provider bridge, Aurea permission broker, Aurea Capture, bounded workers and explicit context manifests. See [Aurea Intelligence architecture](../architecture/AUREA-INTELLIGENCE-AND-SYSTEM-AI.md). | Intended integration through Quaero and shared desktop APIs; modality-specific permissions, visible capture indicators and explicit remote-data disclosure are mandatory. No integrated runtime is claimed. |
| **Aurea Media API** | Library/API | Project name; a specific etymology is not recorded. | Shared, bounded media APIs and runtime capability reporting for first-party applications. | Planned extension of the existing `aurea-media` image-decoding foundation; general GStreamer pipeline integration is not implemented. | Rust primary; native multimedia libraries remain isolated behind maintained adapters. | Future GStreamer pipeline and PipeWire integrations follow the platform policy in [Aurea Media Service](../architecture/AUREA-MEDIA-SERVICE.md); FFmpeg is not selected or installed in the current image. | Shared capability contract; no direct UI and no compositor/GPU ownership. |

## Preinstalled Command-Line Software

AureaOS preinstalls **GNU Nano** as its lightweight, approachable terminal text editor. It is suitable for quick edits to configuration files, scripts and text documents without requiring users to learn modal editing commands.

- **Preinstalled:** `nano` — provided by the official Fedora 45 repositories and included in the KIWI image package manifest.
- **Optional from Fedora repositories:** `vim` and `neovim` — available for users who prefer modal editing or a more extensible development-oriented terminal editor. They are not installed in the base image.
- **Default footprint:** only Nano is selected as the bundled interactive terminal editor; AureaOS does not install Vim and Neovim together or add a separate editor stack.

This keeps the base image practical without imposing additional editor packages on users who do not need them. Package selection is defined in `tools/iso/fedora/config.xml`; the image configuration hook verifies that Nano is present in the target root.

## Third-Party Applications

Third-party end-user applications are intentionally outside the current AureaOS image scope.

The initial system is focused on the AureaOS desktop, its first-party components, services and applications. Do not bundle LibreOffice, VLC, OBS, external media players, office suites, document viewers or other third-party GUI applications at this stage.

A future application-store strategy may be evaluated separately. It does not authorize installing or presenting third-party applications as part of the current base image.

AureaOS-developed applications should own their product experience and follow the shared Human Interfaces contract. The current image selects GStreamer and PipeWire as system multimedia infrastructure; FFmpeg is not selected or installed. These libraries are distinct from bundled third-party end-user applications.

## Shared UI and Language Contract

All first-party desktop and system applications should follow [AureaOS Human Interfaces](../human-interfaces/README.md), including shared semantic design tokens, light and dark themes, typography, spacing, controls, icons, and interaction patterns.

The current CSS token set in `Aurea-Design/design-system/tokens/` is the source of truth for implemented design values. Native toolkit mappings should consume the same semantic contract rather than create competing palettes.

Reusable cross-toolkit UI components are not implemented.

Aurea Sans remains the primary typeface candidate, not a confirmed font selection. The final font and fallback stack remain open.

Interfaces must support:

- Keyboard navigation.
- Visible focus.
- Accessible labels and feedback.
- Scalable text.
- Reduced-motion preferences.
- Consistent product names and plain-language copy.

Application layouts may differ to suit their tasks while retaining AureaOS visual and linguistic identity.

The default UI language and localization policy have not been established and remain open decisions.

## Scope Notes

The current Roma 1.0 direction includes:

- Aurea Desktop and its desktop/session foundation.
- AureaOS Human Interfaces and shared design resources.
- Quaero global search.
- Fides file manager.
- Aurea Wallet as a mandatory first-party system application and release requirement.
- Aurea Store as a future first-party application; external application sources are not enabled in the current image.
- Aurea Update.
- Aurea Time.
- The system tools labeled “planned for Roma 1.0” in the catalog.

AureaOS Roma 1.0 will not be released without a functioning Aurea Wallet that has passed security validation. Wallet is a release requirement, not an optional application or a feature that may be postponed to a later release.

Their scope and implementation remain subject to development and validation. Inclusion in the Roma 1.0 direction is not a claim that the components are already implemented or complete.

The following remain candidates or exploratory ideas, not Roma 1.0 commitments:

- Sonus.
- Explora as a first-party browser.
- Aurea Greeter.
- Aurea Media API.
- System-level passkeys.
- Aurea Intelligence system AI integration.

Third-party end-user applications are not part of the current Roma 1.0 image scope. The project will first develop and integrate its own desktop applications and services; any later external application source requires a separate product decision.

Aurea Time is the single planned system for backup and restore, including full-system restore. Btrfs native snapshots are not part of the design.

The two active update domains are distinct:

1. Fedora base packages.
2. AureaOS-specific system components.

A third-party application update domain is not enabled or approved; any future proposal requires a separate product decision.

The mechanisms for the first two update channels are not yet implemented.

## Display Intelligence

| Name | Category | Name origin | Purpose | Status | Programming language | Technology / toolkit | UI integration |
|---|---|---|---|---|---|---|---|
| **Aurea Display Intelligence** | System subsystem | Descriptive project name. | Discover display capabilities and coordinate display mode and refresh policies. | Implemented foundation / early prototype: shared API and initial compositor-owned Display Manager provider are connected to the Calloop KMS configuration queue for fixed-mode, scale, and position requests. Enable/disable, adaptive refresh, verified VRR, full capability provider, and UI remain incomplete. | Rust. | DRM/KMS, Smithay GLES presenter registry, Calloop transaction owner, and shared `aurea-desktop-api` contract. | Planned Settings → Display & Video interface; no finished settings UI yet. |
| **Display Capability Service** | System service | Functional name. | Discover and maintain per-display capabilities, including supported modes, connector identity, and VRR availability and limits where reliably exposed. | Planned; part of Aurea Display Intelligence. Initial connector and mode discovery foundations exist in the compositor. | Rust primary where appropriate. | DRM/KMS, connector properties, EDID, and driver-reported capabilities; exact interfaces remain open. | Supplies capability information to display settings and policy; not a separate user-facing application. |
| **Aurea VRR** | System service / display strategy | Project name plus standard abbreviation for Variable Refresh Rate. | Use variable refresh on compatible display pipelines, coordinating with frame presentation within effective hardware and driver limits. | Planned; not implemented. The current renderer/service path deliberately selects fixed-refresh modes only and does not claim VRR availability. | Rust primary where appropriate. | Requires verified DRM/KMS VRR properties, effective range, and compositor presentation support across the complete GPU/driver/connector/display path. | Only expose verified availability and effective status in future Display & Video settings. |
| **Aurea Fixed Refresh** | System service / display strategy | Descriptive project name. | Select a suitable supported fixed refresh mode when VRR is unavailable or unsuitable. | Implemented foundation / early prototype: hardware-independent mode selection and initial transactional fixed-mode KMS application are connected through the compositor display-manager bridge. Live cadence policy, adaptive behavior, and hardware validation remain incomplete. | Rust. | DRM/KMS mode setting through the compositor-owned Smithay GLES presenter path; verified fallback behavior and physical testing remain required. | Automatic fallback and manual fixed-rate selection in future Display & Video settings. |
| **Display Policy Engine** | System service | Functional name. | Choose per-display resolution and refresh policy using hardware capabilities, frame cadence, desktop context, power policy, and user preferences. | Planned; part of Aurea Display Intelligence. | Rust primary where appropriate. | Policy module integrated with display capability discovery and the DRM/KMS backend; exact service API remains open. | Provides the Automatic — AureaOS behavior and respects manual overrides. |

These display components are architectural modules within Aurea Display Intelligence, not five separate applications or independent daemons by default.

Their final process boundaries will be decided during implementation.

The compositor supplies output lifecycle and presentation information and coordinates changes, but it must not become the owner of the entire display policy.

DRM/KMS and the graphics driver expose and apply hardware capabilities; AureaOS owns the policy and user experience.

No universal VRR range or minimum refresh rate is assumed.



## Status update — 10 December 2026

Aurea Terminal has its own bilingual application documentation at `docs/apps/aurea-terminal/`. **Update 18 December 2026:** it is now a native Wayland application (implemented and unit-tested; not verified on AureaOS and not integrated with the Shell menu, localization, persistent preferences, appearance or notification providers) rather than backend foundations only. The system notification service core is documented in [Aurea Notification Service](../architecture/AUREA-NOTIFICATION-SERVICE.md). All current implementation and documentation work takes place directly on `main`; this status note does not imply that the graphical application or its end-to-end workflows are complete.
