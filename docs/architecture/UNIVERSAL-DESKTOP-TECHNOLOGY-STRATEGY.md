<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS — Universal Desktop and Technology Strategy

- Status: Product and architecture direction; individual integrations remain subject to implementation and verification.
- Current release baseline: Fedora Linux 45, amd64. This is a deployment choice, not a permanent platform lock.
- Product: AureaOS Roma 1.0 and the longer-term Aurea Desktop ecosystem.

## 1. Product conclusion

AureaOS is a desktop for people, not a desktop for a technical demographic. It must be approachable to children, older adults, first-time computer users, students, creative professionals, office workers, administrators and software developers.

These are not separate desktop editions or rigid user profiles. They are different needs that one coherent desktop should serve through progressive disclosure, sensible defaults, accessible interaction, optional advanced tools and user-controlled preferences.

The product promise is:

**Simple by default, capable when needed, accessible from the beginning.**

A user should not need to understand Linux, a terminal, a package manager, a codec, a display server or a permission model to perform ordinary tasks. Advanced users must still be able to inspect, automate, configure and develop without artificial restrictions.

Multimedia and productivity are core desktop capabilities, not optional extras or future decorations.

## 2. Universal experience requirements

### 2.1 Accessibility is foundational

Accessibility is an architectural requirement for Aurea Desktop, Human Interfaces and first-party applications. It must not be postponed to a final polish phase.

The product must progressively support:
- scalable text and UI, high contrast, clear focus indication and reduced motion;
- keyboard-only navigation and discoverable shortcuts;
- mouse, touchpad, touchscreen, stylus and switch-friendly interaction where hardware and protocol support permit;
- screen-reader semantics, accessible names, roles, states, actions and change notifications;
- screen magnification, text-to-speech and speech input integrations;
- captions/subtitles, audio-device clarity and controls that do not rely on color alone;
- simple language, predictable confirmations, undo/recovery and safe defaults.

Children and older adults benefit from the same fundamentals: clear language, large targets, consistent behavior, understandable feedback and protection from destructive mistakes. Do not stereotype users or hide capabilities based on age.

Use the Linux accessibility ecosystem rather than inventing a private incompatible interface. Evaluate AT-SPI2 over D-Bus as the interoperability layer for assistive technologies and AccessKit as a possible Rust-facing abstraction for AureaOS-native controls. The selected Rust-native UI architecture must expose meaningful accessibility trees and be tested with real assistive technology, including Orca. These are integration targets, not claims of current support. GNOME/KDE/Xfce UI frameworks are not acceptable dependencies for first-party AureaOS surfaces.

### 2.2 Progressive disclosure, not separate editions

- First-run experience should offer a small set of clear, reversible choices and explain them in ordinary language.
- Default surfaces should emphasize common actions; advanced controls remain discoverable rather than removed.
- Settings should use consistent terminology, previews and safe reset paths.
- Destructive actions require clear consequences and recovery options where possible.
- Touch targets, keyboard focus, scaling and contrast must be considered in the shared design system.
- Provide optional simplified layouts or guided experiences only when they solve a real task; do not create a second, divergent desktop shell.

### 2.3 Productivity and creative work

Aurea Desktop should make it easy to find, open, organize, create, share and recover work. The product direction includes:
- Fides for files, archives, external storage, previews and common file operations;
- Quaero for applications, files, settings and permitted system actions;
- notifications, clipboard, workspaces, multi-window and multi-monitor workflows;
- document, office, mail, browser and collaboration applications through a curated third-party ecosystem initially;
- screenshots, screen recording, camera, microphone, audio routing and media playback;
- local-first search and essential workflows that do not require a cloud account;
- backup and restore through Aurea Time.

Do not attempt to write an office suite, browser, mail client, video editor or every codec for Roma 1.0. Integrate mature applications through documented system interfaces and Flatpak portals, then consider first-party applications only where they create a clear product advantage.

### 2.4 Developer and administrator workflows

Advanced tools are a first-class use case but must not dominate the default experience:
- a reliable terminal and shell;
- developer tools, compilers, debuggers, Git and language toolchains;
- isolated development environments and containers, with clear resource and permission controls;
- logs, diagnostics, hardware information and system status presented both graphically and through standard CLI tools;
- automation and documented APIs for supported desktop services.

Do not make developer tools a mandatory part of the base image if they can be installed cleanly through Aurea Store or documented system packages.

## 3.1 Technology independence and replaceability

A selected foundation is the current implementation baseline, not a permanent marriage. AureaOS commits to its product behavior, user data contracts and documented APIs; it does not promise lifetime allegiance to a particular upstream project, graphics API, compositor framework, distribution or kernel.

Apply the following rules to every foundational dependency:

- **Own the contract, reuse the implementation.** AureaOS defines stable internal interfaces for product behavior and places third-party APIs behind adapters. Do not leak Smithay, EGL, OpenGL, libseat, Fedora package types or distribution-specific paths into unrelated product/domain crates.
- **Keep policy above mechanism.** Window behavior, focus policy, workspace rules, themes, accessibility semantics and user preferences belong to AureaOS. A backend translates those decisions into the active platform's mechanisms.
- **Separate domain state from platform resources.** Product state must not require a live DRM object, EGL context, Wayland resource, systemd unit or RPM metadata to be represented, tested or persisted.
- **Use capability-based interfaces.** Discover and report supported features at runtime. Do not assume every renderer, display backend, device, kernel or distribution offers identical capabilities.
- **Keep adapters replaceable, not needlessly generic.** Introduce a boundary where a dependency crosses a product/component boundary or owns a likely migration seam. Do not create speculative plugin frameworks or abstract every small function.
- **Version contracts and define failure behavior.** Each adapter documents ownership, threading, lifecycle, errors, capability discovery and shutdown. Migrations must preserve observable product behavior or document an intentional change.
- **Maintain a migration path.** A replacement proposal includes a compatibility matrix, upstream health/license review, a prototype behind the same contract, hardware/CI evidence, rollback plan and data/config migration where applicable.

### Replaceable seams

| Current baseline | AureaOS-owned seam | What must remain independent |
|---|---|---|
| Smithay + Wayland server integration | Compositor policy, window/surface lifecycle contracts, input/focus policy, output inventory | Desktop policy and app/service APIs must not depend on Smithay types |
| EGL + OpenGL GLES renderer | Scene graph, render commands, textures/surfaces, output capabilities and presentation contract | Window management, shell state, settings, animations and app contracts |
| DRM/KMS + libseat + udev | Display-device/session backend and output lifecycle contract | Product display preferences, output identity policy and recovery state |
| Fedora 45 + RPM/KIWI | OS integration profile: package manifest, service integration, initramfs/boot and image builder | Product configuration, application APIs, user data formats and desktop UX |
| Linux kernel interfaces | Narrow device/input/display/process adapters and documented syscall/device assumptions | Product logic and persistent data; no claim that arbitrary non-Linux kernels are supported |
| PipeWire/GStreamer and other system services | Media/audio capability APIs and service adapters | Media UX, routing policy, user preferences and application-facing contracts |

### What portability means for AureaOS

The first supported platform remains **Linux**. Replaceability does not mean pretending that Windows, macOS, BSD and Linux share the same kernel, process, device or security model. It means that a future Linux distribution change, compositor framework change, renderer change or system-service replacement should be a bounded engineering project rather than a rewrite of the desktop's product logic.

Changing Wayland or the Linux kernel would be a major platform port, not a routine backend swap. The architecture should reduce unnecessary coupling, but must not hide fundamental differences behind misleading lowest-common-denominator APIs.

### Dependency review questions

Before a foundational dependency is adopted or expanded, record:
1. Which AureaOS contract does it implement?
2. Which crates/modules are allowed to know its native types?
3. Can the product state and policy be tested without it?
4. How are capabilities, failure, hotplug, shutdown and version changes represented?
5. What would have to change to replace it, and which user-visible behaviors/data must remain stable?
6. Is the abstraction justified by a real boundary, or is it speculative indirection?

## 3. Technology selection model

AureaOS uses three adoption lanes. A new technology is welcome, but novelty alone is not a reason to make it a system dependency.

### Lane A — Foundation

Use for core boot, session, input, display, security and everyday multimedia:
- mature upstream project, clear maintenance and security process;
- available in Fedora stable or with a documented, supportable backport;
- stable interfaces and known upgrade path;
- observable failure modes, tests and practical recovery;
- no dependence on another desktop environment.

### Lane B — Product integration

Use established infrastructure behind AureaOS-owned APIs and user experience. Examples include PipeWire, WirePlumber, GStreamer, Flatpak, XDG Desktop Portal, AT-SPI2, libinput and NetworkManager.

AureaOS owns policy, UX, integration and product-specific contracts, not a duplicate implementation of mature infrastructure. The platform layer must be reused rather than reimplemented.

### Lane C — Research and incubation

New, immature or rapidly evolving projects may be evaluated in isolated prototypes:
- separate crate, process or feature flag where appropriate;
- no mandatory boot/session dependency;
- no unreviewed transitive dependency added to the stable base;
- explicit version, license, maintenance, security and compatibility review;
- comparison against a stable baseline;
- promotion only after measurable benefit and a migration/rollback plan.

Experimental work can inspire AureaOS APIs or eventually replace a component, but must not silently become a release requirement.

## 4. Recommended technology map

This is a direction and evaluation map, not a claim that the components are integrated.

| Domain | Recommended foundation | AureaOS responsibility | Maturity / decision |
|---|---|---|---|
| Base OS | Fedora Linux 45 stable, kernel and packaged drivers; official Fedora 45 and updates repositories only in the current Live image | Product integration, package policy and supported hardware matrix | Foundation; no RPM Fusion, COPR or other third-party repositories are enabled in the current image |
| Session and services | systemd, D-Bus, logind/session mechanisms already selected | Aurea session lifecycle, service policy and user-facing controls | Foundation |
| Wayland compositor | Smithay, Wayland protocols, Calloop, libseat; Fedora DRM/KMS, udev and libinput interfaces | Aurea compositor, shell, scene composition, input policy and window behavior | Current Linux baseline; isolate behind compositor/session adapters and AureaOS-owned policy contracts |
| Rendering | Smithay GLES2 through EGL only | Aurea scene composition, output policy and presentation integration | Current GLES/EGL implementation; isolate renderer contract so another backend can be evaluated without rewriting compositor policy |
| Input | libinput, xkbcommon, kernel input interfaces | Unified settings, interaction policy, gestures and accessible behavior | Foundation |
| Audio/video routing | PipeWire + WirePlumber | Aurea controls, device UX, privacy indicators and routing UI | Foundation/product integration |
| Media pipelines | GStreamer 1.x | Aurea Media API, supported-format policy, capture/playback workflows | Product integration; Fedora Linux 45 packages GStreamer 1.26.x |
| Still-image decoding | System libjpeg-turbo/TurboJPEG initially; evaluate other maintained decoders by format | aurea-media API, validation, limits, errors, scheduling and backend isolation | Conditional; ABI probe on Fedora and Fedora required |
| Sandboxed apps | Fedora Flatpak package; no remotes configured in the current Live image | Future Aurea Store integration, curated catalogue, permissions and app lifecycle UX | Deferred product integration; source and remote policy require explicit approval |
| App/system interoperability | XDG Desktop Portal + AureaOS portal backend | Native file chooser, screenshot, screencast, settings, open URI and permission UX | Product integration; implement only supported interfaces |
| Accessibility | AT-SPI2, Orca ecosystem; evaluate AccessKit for Rust-native UI | Accessible widget contracts, semantics, testing and settings | Required product capability; toolkit integration to prove |
| Text and typography | Approved AureaOS fonts; evaluate Parley or cosmic-text for Rust text layout | Shared text API, spelling, substitutions and typography | Candidate libraries; prototype before commitment |
| Native UI toolkit | Rust-native AureaOS Human Interfaces library; Rust crates evaluated for text, shaping, accessibility and layout | AureaOS owns controls, layout, themes, accessibility semantics and reusable presentation | No GNOME/KDE/Xfce toolkit or framework dependency; exact crate selection remains open |
| Networking | NetworkManager | Aurea network UI and connectivity workflows | Foundation |
| Documents and office | Mature third-party applications, Flatpak where suitable | Integration, file associations, portals and consistent UX | Product integration; no office suite rewrite for Roma 1.0 |
| Development | Fedora toolchains and curated developer packages; containers where justified | Friendly developer setup, diagnostics and optional tool bundles | Product integration |
| Backup/recovery | Btrfs foundation as selected; Aurea Time owns user workflow | Backup, restore, recovery validation and clear UX | First-party product responsibility |

Version examples above describe the Fedora Linux 45 package baseline reviewed for this document, not a permanent pin. The dependency register must record exact package versions, architectures, source repositories, runtime/build roles and verification evidence.

## 5. Multimedia strategy

Multimedia must be a system capability with clear boundaries.

- PipeWire transports and routes audio/video streams; WirePlumber manages session policy and device behavior.
- GStreamer provides modular playback, recording, encoding, muxing, streaming and media pipeline building blocks. Select plugins and codecs deliberately; plugin availability, patent/licensing and redistribution rules vary.
- aurea-media provides a stable AureaOS-owned API for still-image decoding and future image operations. It must not own renderer textures or compositor scene composition.
- aurea-capture coordinates capture sessions and permissions; PipeWire/GStreamer adapters perform stream transport and encoding. The compositor supplies only the authorized final frames.
- Hardware acceleration is an optimization, never the only path. Keep a tested software fallback where feasible.
- Decode and encode work must not block the compositor render/presentation thread.
- Untrusted media parsing requires bounded memory/time, strict validation, prompt security updates and a process-isolation review before broad exposure to arbitrary content.

Do not create a monolithic Aurea Media daemon now. Start with small libraries and adapters. Introduce a dedicated restricted helper process only when the threat model, multiple clients or fault containment justify it.

## 6. Interoperability and sandboxing

A Wayland-only product with a native GLES2/EGL compositor has real compatibility costs. AureaOS must not imply that every Flatpak application will work.

- Prioritize native Wayland applications and test real Flatpak packages on Aurea Desktop.
- Use XDG Desktop Portal as the supported permission-mediated bridge for file access, opening URIs, screenshots, screencasts, settings and other supported functions.
- Develop an AureaOS portal backend for the interfaces the compositor and shell can genuinely provide. Do not depend on GNOME/KDE desktop backends or import their desktop session.
- Keep the portal frontend's security model: validate requests, enforce least privilege, require consent for sensitive resources and isolate applications.
- Publish a compatibility matrix with tested application, architecture, runtime, Wayland protocol and graphics requirements.
- If an application requires X11/XWayland, mark it incompatible with the initial Wayland-only target unless a separately approved solution exists. Evaluate OpenGL and other application graphics requirements independently against Fedora/Mesa runtime support; the compositor's own renderer remains Smithay GLES2/EGL. Do not change the compositor architecture to accommodate an application implicitly.

## 6.1 Cross-device continuity and sharing

AureaOS should exchange files, media and links with Android, iOS/iPadOS, macOS and other desktops. Keep two separate product concepts:

- **Aurea Link:** peer discovery, explicit pairing, local transfer, integrity, safe receive storage and device trust.
- **Aurea Share:** the desktop Share action and destination registry, handing user-selected content to Aurea Link or an installed application such as Telegram/WhatsApp. The user confirms the final recipient/action in that application; do not automate private messaging APIs.

First interoperability candidate: the published LocalSend Protocol v2.x (review current v2.2 spec), using authenticated HTTPS app-to-app transfer, receiver approval, integrity checks and bounded streaming. Discovery is not authentication. Provide manual IP/QR fallback for networks that block multicast. Review protocol version, license, upstream security and Fedora compatibility before implementation; do not copy or bundle LocalSend application code by assumption.

Evaluate KDE Connect as an optional peer ecosystem, not a required KDE/Qt desktop dependency. A future Aurea Link mobile companion can integrate Android Sharesheet and iOS Share Extensions; macOS interoperability should initially use existing compatible clients. AirDrop/AWDL/OWL remains experimental research and is not a Roma 1.0 promise.

Do not create an always-on monolithic daemon for the first milestone. Start with small Rust libraries and session-scoped listeners. Pairing, consent, sender/file summary, collision-safe names, bounded temporary storage, hash verification, atomic publication, cancellation and revocation are mandatory. No silent overwrite, auto-open, clipboard/message/contact access or unauthenticated fallback.

The first milestone is local file/link/text handoff, not live media streaming, cloud sync or message mirroring. Full design: [Aurea Link and Aurea Share](AUREA-LINK-SHARE.md).

## 6.2 Online-service sharing

Aurea Share must also hand selected local content directly from Fides, image/PDF viewers and media/document apps to online services. This is distinct from Aurea Link's local device-to-device transport.

Use official provider APIs/OAuth where the provider permits the exact action and account type; otherwise use a supported share/deep link or registered desktop application handoff. Never claim all providers permit personal-account direct messaging or publishing. Telegram Bot API is not a personal-user API; WhatsApp Cloud API is a Business Platform; Facebook publishing is Page-oriented; Instagram publishing is limited to eligible Professional accounts; Reddit API access and commercial use require approval review; YouTube Data API supports authenticated channel uploads, not arbitrary chat sharing.

Build a provider-neutral capability registry (content types, actions, account class, OAuth scopes, file limits, quotas, review/commercial constraints and required confirmation), then small per-provider adapters. OAuth tokens belong in the system credential store; use least privilege and PKCE where supported. Never embed confidential client secrets in desktop binaries. No scraping, private endpoints, UI automation to bypass limits or silent publication.

Full research and architecture: [Aurea Share Online Integrations](AUREA-SHARE-ONLINE-INTEGRATIONS.md).

## 7. Native UI toolkit decision

Do not select a toolkit because it is popular or because it is written in Rust. A native AureaOS toolkit must be evaluated against:
- Wayland client and compositor integration without X11/XWayland;
- GLES2/EGL compatibility using the OpenGL ES/EGL rendering path;
- text shaping, bidi, complex scripts, font fallback, IME and clipboard;
- AT-SPI2/AccessKit semantics and screen-reader behavior;
- keyboard, pointer, touch, stylus, high-DPI and fractional scaling;
- performance, memory, startup, theming and animation;
- stable APIs, upstream health, license and Fedora packaging;
- testability and maintainability for a small team.

Prototype at least one representative settings window, a text-heavy form, a file picker and an accessible control before selecting. Evaluate Parley/cosmic-text as text-layout building blocks, not as complete UI toolkits. AccessKit is an accessibility building block, not a substitute for a complete toolkit or a complete AT-SPI2 integration.

AureaOS Human Interfaces should define design tokens, interaction contracts and accessibility semantics independently of whichever rendering/widget implementation is selected.

## 8. Technology lifecycle and dependency governance

Every dependency must have an owner and an entry in the English and Italian dependency registers.

Record:
- exact package/crate and version, upstream and Fedora package name;
- runtime, build-time, test-only or optional classification;
- license and redistribution conditions;
- stable API/ABI expectations and supported version range;
- security policy, update cadence and known advisories;
- required features/plugins/codecs and their optionality;
- Fedora development verification and Fedora target verification;
- fallback, replacement and removal plan.

Use Fedora stable as the compatibility authority. Fedora is the fast development workstation and early-warning environment. A Fedora-only success does not establish Fedora compatibility.

Prefer Fedora-packaged shared libraries for system integration. Avoid vendoring or static bundling without a documented reason. Do not pin to an old vulnerable version merely to preserve a probe result; track supported ABI ranges and security updates.

## 9. Quality gates for user-facing capabilities

A feature is not ready merely because it compiles. Before release, assess:
- accessibility with keyboard-only operation and assistive technology;
- usability with first-time users and people with different needs;
- touchpad, touchscreen, pointer and multi-monitor behavior where relevant;
- performance on modest supported hardware and resource limits;
- offline/local-first behavior and privacy;
- permission denial, cancellation, failure and recovery;
- Fedora package/runtime compatibility;
- security updates, logging and diagnostics;
- documentation and support boundaries.

The quality bar applies to the default experience, not only to an optional accessibility or advanced mode.

## 10. Immediate priorities

1. Continue the current desktop foundations and complete real hardware validation of the Smithay GLES2/EGL, DRM/KMS, display and input path.
2. Keep the JPEG task narrowly scoped: validate the existing TurboJPEG probe on Fedora and Fedora before implementing aurea-media.
3. Preserve and advance aurea-capture through explicit PipeWire/GStreamer adapters and portal contracts, without moving encoding into the compositor.
4. Design the AureaOS portal backend requirements before relying on Flatpak applications for core workflows.
5. Establish accessibility contracts in Human Interfaces and evaluate AT-SPI2/AccessKit before choosing the native widget toolkit.
6. Prototype candidate text/UI stacks with the actual Wayland/GLES2/EGL constraints before making a toolkit decision.
7. Build the application compatibility matrix and curate the Roma 1.0 productivity/media app set.
8. Review and prototype Aurea Link interoperability before approving any network-transfer dependency or companion application.

No new crate, system package, daemon or UI toolkit is approved solely by this strategy document. Each implementation still requires a focused design, dependency-register entry, tests and Fedora/Fedora verification.
