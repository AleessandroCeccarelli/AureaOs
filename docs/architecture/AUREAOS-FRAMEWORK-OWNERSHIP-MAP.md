<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Framework Ownership Map

- Status: source-backed architecture audit; implementation status is intentionally distinguished from target architecture.
- Branch: `main`.
- Governing architecture: [AureaOS Native Framework Architecture](AUREAOS-NATIVE-FRAMEWORK-ARCHITECTURE.md).
- Purpose: identify existing owners and real gaps before introducing shared framework infrastructure.

## 1. Audit rules

This map records what was visible in the current workspace manifests, source trees and inspected implementation files. A crate's presence proves that code exists, not that every planned behavior is complete. A documented target is not treated as an implemented feature.

The map is not permission to duplicate existing managers. Before adding a shared primitive, identify at least two real consumers and verify that they need the same semantics.

## 2. Current workspace inventory

The root Cargo workspace currently includes these relevant ownership areas:

| Area | Current crate(s) | Current responsibility evidenced by source |
|---|---|---|
| Shared desktop contracts | `aurea-desktop-api` | Technology-independent desktop contracts, typed controllers/channels, shutdown signal and compositor service/factory interfaces. |
| Input domain | `aurea-input` | Hardware-neutral device identity, lifecycle, pointing-device registry, mouse, acceleration, buttons, scroll, shake, touchpad, gestures, touchscreen calibration, absolute-output mapping, keyboard layout selection and guided keyboard geometry identification. |
| Linux Input provider | `aurea-input-linux` | Direct libinput context, session-mediated device access, native Calloop event source, event normalization, ingress envelopes and provider device/configuration registry; active compositor ingress is wired. Remaining event-policy and Smithay boundary extraction are tracked separately. |
| Compositor | `aurea-compositor` | Current Wayland compositor and desktop protocol integration; still has transitional Smithay dependencies for Wayland frontend, input, DRM/KMS, session and rendering. |
| Shell/session | `aurea-shell` | Desktop session lifecycle, Shell runtime, desktop interaction, preferences and coordination of user-facing services. |
| Desktop composition | `aurea-desktop` | Process entry point/composition root, compositor factory, desktop preferences and persistent diagnostics. |
| System status | `aurea-system-status` | Modular audio, Bluetooth and network status providers/adapters. |
| Security | `aurea-security` | Application grants, cryptographic primitives, Linux integration, IPC, Shield and ClamAV-related integration. |
| Storage | `aurea-storage`, `aurea-storage-local` | Shared storage contracts/service and local platform implementation. |
| Clipboard | `aurea-clipboard`, `aurea-wayland-clipboard` | Clipboard service and Wayland integration boundary. Preserve as an existing domain; do not rebuild it as framework infrastructure. |
| Notifications | `aurea-notifications`, `aurea-notification-client`, `aurea-push` | Notification service core, client contract and push integration. Shell contains presentation and session integration. |
| Power | `aurea-power-manager` | Policy-driven power service core and logind integration. |
| Media and capture | `aurea-media`, `aurea-capture` | Media pipeline and capture-session contracts/core. |
| Color and appearance | `aurea-color`, appearance contracts/client | Color-management services and appearance preferences/contracts. |
| Text and fonts | `aurea-text-services`, `aurea-font-services` | Shared text/input-content services and renderer-independent font services. |
| Human interface | `aurea-human-interfaces` | Shared UI primitives, localization and interaction/design rules. |
| Intelligence | `aurea-intelligence-host` | Host-side intelligence integration boundary. |
| Terminal | `aurea-terminal-core`, `vt`, `screen`, `completion`, `runtime`, `app`, `wayland` | Modular terminal implementation. Its completed user-declared behavior is outside this framework migration. |

This inventory is not an exhaustive audit of every source file in every crate. It is the workspace-level ownership baseline for the next implementation steps.

## 3. Existing framework-like primitives: reuse, do not duplicate

### 3.1 Shared contracts and shutdown

`Aurea-APIs/aurea-desktop-api/src/lib.rs` already defines:
- technology-independent shared API modules;
- `ShutdownSignal`;
- `CompositorService`;
- `CompositorFactory`;
- `CompositorCreateInfo`, the explicit transfer object for compositor dependencies.

**Current owner:** `aurea-desktop-api` owns shared desktop contracts.  
**Limit:** these interfaces do not yet constitute a system-wide service runtime, dependency graph, readiness protocol or supervision model.

### 3.2 Desktop runtime and session lifecycle

`Aurea-Shell/aurea-shell/src/runtime.rs` defines `ShellRuntime`, which coordinates Shell state and attaches existing domain services/controllers. `session.rs` defines the desktop session states Starting, Active, Locked, Stopping and Stopped.

**Current owner:** Shell owns desktop-session and user-interaction lifecycle.  
**Limit:** this is a Shell/session runtime, not a generic system framework runtime. It must remain the owner of Shell policy; it must not become the owner of unrelated platform service state.

### 3.3 Shell event delivery

`Aurea-Shell/aurea-shell/src/event_bus.rs` defines a Shell-internal event channel using `std::sync::mpsc::channel`.

**Current owner:** Shell owns its internal `ShellEvent` channel.  
**Limit:** the channel is unbounded and scoped to Shell. It is not a suitable default for a system-wide event fabric with explicit queue bounds, overflow policy, ordering scope, cancellation and subscriber lifecycle. Do not silently broaden its scope or replace it before real consumers and semantics are defined.

### 3.4 Desktop composition and diagnostics

`components/aurea-desktop/src/main.rs` is the process entry point. It initializes diagnostics, loads preferences, creates the compositor factory and starts the Shell/compositor application. `diagnostics.rs` provides persistent per-user logging and a panic hook.

**Current owner:** Desktop composition root owns process-level assembly.  
**Limit:** the inspected diagnostics implementation is a local persistent logger, not yet a shared structured tracing/health/metrics subsystem. The entry point is not yet a general dependency-aware service supervisor.

### 3.5 Input domain

`Aurea-Platform/aurea-input` has no Smithay, libinput, udev or Wayland dependency in its manifest. Its public modules already expose device identity/lifecycle, pointing-device registry, mouse, touchpad, gesture, calibration and output-assignment managers.

**Current owner:** `aurea-input` owns hardware-neutral Input domain behavior.  
**Current integration:** `aurea-input-linux::LinuxInputBackend` is the active Calloop libinput source registered by `server/input.rs`; `server/input/native_dispatch.rs` validates device generations/sequences and dispatches native envelopes. The old `server/input/dispatch.rs` file is absent. Touchscreen contact identity, slot allocation and calibration sessions now use AureaOS-owned `u32` identifiers; conversion to Smithay's `TouchSlot` is confined to the Wayland touch-event adapter. **Limit:** the native dispatcher still has event families awaiting AureaOS policy dispatch, and Smithay input/protocol types remain at other compositor boundaries (pointer/axis state and Wayland seat delivery); tablet-tool ownership, hardware identity, capability snapshots and position state now use AureaOS types, with descriptor conversion confined to the compositor's tablet-v2 adapter. The live ingress is native, but the Input subsystem is not yet fully Smithay-independent.


### 3.6 Common application IPC contract

`Aurea-APIs/aurea-desktop-api/src/ipc.rs` already defines a transport-independent application IPC contract with a major/minor protocol version, request correlation IDs, common error categories, call timeouts, per-application in-flight/queued call limits and payload limits. Its documentation assigns the user session D-Bus transport to service adapters and explicitly separates authentication/authorization from the common contract.

**Current owner:** `aurea-desktop-api::ipc` owns shared application IPC semantics; each service adapter owns its transport endpoint and authorization enforcement.  
**Limit:** this is an application-service IPC contract, not a generic internal framework bus or process supervisor. Do not duplicate its versioning, limits or error vocabulary in a new IPC framework.

### 3.7 Startup and service attachment

`Aurea-Shell/aurea-shell/src/app.rs` constructs controllers and domain services, starts several status/power/clipboard/notification integrations and attaches them to `ShellRuntime`. Some providers are explicitly optional: startup logs an unavailable service and continues. The Shell then runs its event loop and coordinates the compositor worker.

**Current owner:** Desktop assembles the process; Shell startup attaches session-scoped services; each domain owns its provider/service implementation.  
**Limit:** the inspected startup path is explicit procedural composition, not yet a declarative system-wide dependency graph with readiness states and generalized supervision. Preserve the existing optional-service behavior when defining future failure policy.

## 4. Ownership boundaries to preserve

| Responsibility | Sole owner | Must not be duplicated in |
|---|---|---|
| Shared desktop contracts and controller channels | `aurea-desktop-api` | Shell, compositor or platform adapters |
| Hardware-neutral Input state and policy | `aurea-input` | compositor or generic framework core |
| Linux device/session mechanics | Dedicated AureaOS platform adapter boundary (migration target) | Input neutral core or public desktop API |
| Wayland protocol dispatch and surface lifecycle | Compositor | Shell runtime or Input service |
| Desktop session and user-facing interaction policy | Shell | generic framework runtime |
| Process assembly and startup entry point | `aurea-desktop` | domain managers |
| Notification policy/history/expiry | `aurea-notifications` | Shell toast/presentation modules |
| Notification presentation | Shell/Human Interfaces | notification service core |
| Clipboard ownership and data-transfer policy | Clipboard service | Terminal, Shell widgets or compositor |
| Power policy and requests | `aurea-power-manager` | Shell UI |
| System status provider mechanics | `aurea-system-status` | Shell UI and compositor |
| Storage operations and persistence | storage services | each individual consumer's private duplicate store |
| Security grants and enforcement | `aurea-security` and the owning domain's authorization checks | presentation visibility or generic runtime |

The compositor may temporarily bridge Smithay-owned resources during migration. That transitional fact does not change the final AureaOS ownership listed above.

## 5. Confirmed gaps versus existing implementations

The following are framework-level gaps indicated by the inspected sources and manifests. They are not claims that no similar helper exists anywhere else in the repository; each must be checked against further consumers before implementation.

| Capability | Current evidence | Next architectural action |
|---|---|---|
| System-wide runtime composition | Desktop entry point and Shell runtime exist, with different scopes. | Define the minimum system composition contract and lifecycle boundary; keep Shell runtime domain-scoped. |
| Dependency ordering and readiness | No system-wide dependency/readiness contract was identified in the inspected shared API and entry-point files. | Audit all service startup paths; define only the lifecycle states and dependency declarations needed by real services. |
| Supervision and failure propagation | Desktop entry point handles application failure; Shell has its own lifecycle. | Define required/optional service failure semantics and bounded shutdown; do not build a replacement for systemd. |
| Typed cross-domain event delivery | Shared typed controllers/channels exist; Shell has a local unbounded event bus. | Inventory existing channels and consumers before designing a narrowly scoped shared event primitive. |
| Resource ownership/revocation | Domain services and compositor own concrete handles today. | Preserve domain ownership; extract shared RAII/session-scoped resource helpers only where repeated semantics are demonstrated. |
| Bounded task execution | No shared task-execution service was identified in inspected files. | Audit current thread/worker creation. Reuse async/runtime facilities already present before considering a new executor. |
| Configuration and persistence | Multiple domain-specific stores and the storage services already exist. | Keep schemas and policy with their domain; centralize mechanisms only if there is proven duplication. |
| Authorization/capability policy | Security grants and domain-specific permission controllers exist. | Map the existing authorization path end-to-end before proposing a common broker or capability type. |
| Diagnostics/health | Desktop persistent log exists. | Audit tracing and health providers across services; do not replace working logging with an unneeded framework. |
| Versioned IPC | D-Bus interfaces and IPC modules exist in several domains. | Identify actual process boundaries and clients first; do not add a universal IPC layer by default. |

## 6. Modular growth model

AureaOS should grow through domain services and small shared framework capabilities, not through a single central manager.

- **Framework core:** owns only cross-domain lifecycle, composition and shared mechanisms with multiple proven consumers.
- **Domain coordinator:** one coordinator per domain boundary; it owns that domain's lifecycle and authoritative state.
- **Specialist managers:** own focused subdomains and are composed by the domain coordinator.
- **Platform adapters:** translate Linux APIs and external service protocols into AureaOS-owned contracts.
- **Presentation clients:** consume service contracts and own presentation, not privileged device state or service policy.

A new shared module is admitted only when:
1. at least two real domains need the same behavior;
2. semantics are genuinely identical, not merely similar names;
3. one authoritative owner can be named;
4. lifecycle, error, concurrency and resource semantics are explicit;
5. the abstraction removes coupling instead of adding another layer of indirection.

Crate boundaries do not automatically require process boundaries. Use a separate process only for a concrete privilege, isolation, restart, multi-client or deployment requirement.

## 7. Recommended implementation order

1. **Finish the source-level ownership audit:** inspect startup, workers, channels, resource handles, settings and authorization paths in each active service. Extend this map only with verified facts.
2. **Define the minimum system composition contract:** separate process startup from Shell session startup; declare required/optional services, dependency order, readiness, failure and shutdown semantics. Reuse existing contracts where they fit.
3. **Implement one real consumer path:** wire the composition contract to existing services without relocating their domain state. Avoid speculative modules and generic plugin frameworks.
4. **Complete Input as the first full vertical slice:** AureaOS-owned Linux adapter, neutral events, explicit device/session resource lifecycle, and a compositor handoff that no longer exposes Smithay types outside the transitional bridge.
5. **Apply the same framework contracts to Video and Session:** only after the Input path demonstrates which shared primitives are truly reusable.
6. **Migrate compositor and Wayland responsibilities:** remove Smithay only after each live path has a working AureaOS-owned replacement and hardware/client verification.

## 8. Explicit non-goals

- No replacement for systemd, D-Bus, the Linux scheduler, udev, libinput, libseat, DRM/KMS, GBM, EGL, Mesa or hardware drivers.
- No new global event bus, executor, IPC daemon, service manager or plugin ABI without demonstrated need.
- No duplication of Clipboard, Terminal, Input, notification, storage, security or power managers already present.
- No X11/XWayland path.
- No Smithay removal before functional replacement and verification.
- No claim of cross-platform support based only on neutral Rust types.

## 9. Audit limitations

This first map inspected the workspace manifest, top-level crate inventories, selected crate manifests, the Input public module surface, shared desktop API surface, Shell runtime/event/session files and Desktop process entry point/diagnostics. It is a verified starting map, not a line-by-line audit of every workspace crate or every runtime path. In particular, authorization, worker creation, persistence, IPC and resource lifecycle require deeper consumer-by-consumer inspection before implementation decisions are finalized.


## 10. Long-term platform sovereignty: replaceable distribution and providers

The target is not "Fedora with an AureaOS desktop". Fedora 45 is the current development and image baseline. The product architecture must make the distribution a replaceable deployment provider, while AureaOS owns product behavior, service contracts, policy, orchestration, state and user experience.

This is a target architecture, not a claim that the current image can already boot or run on another distribution. Fedora-specific packaging, image creation, service integration and native dependencies remain in the current implementation.

### 10.1 Sovereignty boundary

AureaOS must own:
- system identity, product configuration, release metadata and supported hardware policy;
- service contracts, domain state, policy, permissions and lifecycle;
- composition of AureaOS services and first-party applications;
- desktop session, compositor, Wayland server integration and user experience;
- notification, OSD, audio, video, input, Clipboard, capture, color, connectivity, power and storage product behavior;
- application-facing APIs and compatibility/version policy;
- AureaOS update, recovery, diagnostics, package trust and release qualification;
- platform-provider selection and the adapter contracts used to integrate providers.

A provider supplies a mechanism; it does not become the authority for AureaOS product policy. Examples: a Linux kernel supplies scheduling and device drivers; PipeWire may supply an audio graph engine; a distribution supplies package artifacts and repository infrastructure. AureaOS owns the policy and service contract around the selected provider.

### 10.2 What replaceable Fedora actually means

To replace Fedora, AureaOS must be able to target another compatible Linux distribution through a separately maintained deployment profile. The profile supplies:
- package names and package installation/build integration;
- compiler and native development dependency versions;
- initramfs, bootloader and kernel package integration;
- service-unit and session integration;
- user/group, PAM, polkit/authorization and security-policy integration;
- filesystem layout, system paths and default configuration;
- firmware availability and hardware enablement;
- update/repository/signature metadata and recovery tooling.

The AureaOS product crates must not import DNF/RPM/Fedora-specific types or parse Fedora release metadata to implement domain behavior. Fedora-specific code belongs in the Fedora deployment profile or a narrowly scoped provider adapter.

Distribution portability is a qualification matrix, not a compile-time slogan: each target needs reproducible image creation, boot, installation/update/recovery, security, hardware and release validation.

### 10.3 The platform sovereignty stack

| Layer | AureaOS-owned responsibility | Replaceable provider / external contract | Current state / migration |
|---|---|---|---|
| Product identity and release | Product identity, version policy, release manifests | Distribution metadata, signing and artifact formats | Fedora-branded base is being replaced in image identity; Fedora package base remains current. |
| Build and image factory | AureaOS build orchestration, manifests, validation and release qualification | KIWI, DNF/RPM, alternative image builders and package formats | Current image factory is Fedora/KIWI-specific. Isolate deployment profiles before adding another target. |
| Boot and early userspace | AureaOS boot policy, system activation requirements, recovery contract | UEFI, bootloader, initramfs, kernel and early userspace tools | GRUB2/dracut/KIWI current. Do not write a bootloader or kernel as part of this framework. |
| Kernel and hardware | AureaOS device policy, capability model, resource ownership and adapter contracts | Linux kernel, drivers, firmware, ACPI, HID, evdev, DRM, networking | Linux is the initial substrate; hardware drivers remain upstream/provider-owned. |
| Process and service lifecycle | AureaOS service manifest, dependency graph, readiness, restart policy for AureaOS services, health and shutdown coordination | systemd initially; other service managers only through a provider integration | No AureaOS-wide supervisor contract identified yet. Do not claim ownership of every kernel/system process. |
| Users, identity and login | AureaOS account/session policy, session identity and authorization contracts | PAM, logind/seat provider, NSS, credentials and distribution identity tools | Existing session logic is desktop-scoped; system identity/login boundary requires audit. |
| Device discovery and access | AureaOS device identity, capability registry, policy and lifecycle | udev or another device-event provider; sysfs, kernel device nodes, libseat | Input core exists; current live adapter is compositor/Smithay-coupled. |
| Input | AureaOS Input domain, device policies, gestures, settings and event semantics | libinput initially, evdev/HID provider where justified, seat/device access | Neutral core exists; direct Linux adapter and compositor decoupling remain migration work. |
| Display and Video | AureaOS output identity, mode policy, topology, color, presentation lifecycle and display settings | DRM/KMS, GBM, EGL, Mesa, GPU drivers, codec providers | Current DRM/GBM/EGL integration is Smithay-backed. AureaOS-owned service boundary is target. |
| Compositor and Wayland | AureaOS compositor, protocol policy, surface/window lifecycle and scene ownership | Wayland protocol standards and interoperable client libraries | Current compositor uses Smithay; migration is staged. Wayland remains required. |
| Rendering | AureaOS render graph, scene policy, frame lifecycle and renderer contract | GLES/EGL/Mesa initially; other backend only after explicit decision | Current GLES/EGL path. No assumption of multiple renderers until implemented. |
| Audio | AureaOS audio service, routing policy, device/profile model, permissions, session behavior and UI | PipeWire/WirePlumber initially; ALSA/kernel drivers below them | System-status audio provider exists; end-to-end AureaOS audio service ownership needs audit. |
| Media | AureaOS media APIs, format policy, playback/capture orchestration, capability reporting | GStreamer/codecs/hardware decode providers | aurea-media exists; audit provider boundaries and ownership. |
| Clipboard | AureaOS Clipboard service and transfer policy, app permissions and lifecycle | Wayland data-device/primary-selection protocols and transport adapters | Existing service and Wayland integration; preserve, do not rewrite as framework core. |
| Notifications and OSD | AureaOS notification policy, identities, history, expiry, priority, presentation and OSD coordination | Freedesktop notification interoperability and app transports | Notification core and Shell presentation exist; inspect transport/history completeness separately. |
| Capture and recording | AureaOS capture sessions, consent, authorization, source selection and lifecycle | PipeWire portal/stream providers, compositor capture hooks and codecs | Capture core exists; source/portal/recording pipeline requires audit. |
| Connectivity | AureaOS network policy, profiles, permissions, status and user experience | NetworkManager initially; wpa_supplicant/iwd and kernel interfaces as providers | Network status monitor exists; command/configuration ownership requires audit. |
| Bluetooth and peripherals | AureaOS pairing, trust, permissions, device capabilities and UX | BlueZ initially, kernel/HCI and firmware | Status/command/pairing providers exist; security and lifecycle paths need audit. |
| Power and thermal | AureaOS power policy, actions, user preferences and state | logind, UPower, kernel power interfaces, firmware/ACPI | Power manager exists; verify complete policy and provider isolation. |
| Storage and filesystems | AureaOS storage contracts, volumes, mount policy, permissions, recovery and file UX | Linux VFS, Btrfs/ext4, udisks2 or scoped mount provider | Storage contracts and local adapter exist; removable media and recovery need audit. |
| Security | AureaOS trust model, application grants, policy, secrets, audit and Shield | kernel security mechanisms, SELinux, crypto libraries, TPM, ClamAV provider | Security crate exists; define system-wide trust boundaries and distro security profile. |
| Applications and packaging | AureaOS application identity, permissions, install/update UX, Store and lifecycle | RPM, Flatpak, OCI or a future Aurea package format | Current package/install strategy is Fedora-first; app catalog is deferred. |
| Updates and recovery | AureaOS update authority, signed manifests, staged deployment, rollback, recovery and compatibility policy | Package/image providers, boot slots/snapshots and signing infrastructure | Aurea Update is intended as sole installed-system update path; full enforcement is not yet complete. |
| Configuration and settings | AureaOS schema, ownership, validation, migration, user/system scope and API | Filesystem and secret-storage providers | Domain stores already exist; do not centralize domain meaning. |
| Time and localization | AureaOS user-facing time/locale policy, formatting and settings | system clock, timezone database, chrony/timesyncd and locale data | API contracts exist; authoritative service boundaries need audit. |
| Printing and scanning | AureaOS device discovery, permissions, queue UX and job lifecycle | CUPS/IPP, SANE and hardware providers | Future domain; no current ownership claim. |
| Camera and sensors | AureaOS privacy, permissions, device inventory and media/session integration | PipeWire, V4L2, libcamera, kernel sensor interfaces | Future/partial; require capability audit before implementation. |
| Accessibility | AureaOS accessibility contracts, user preferences and desktop behavior | AT-SPI and assistive technology interoperability | Human Interfaces/accessibility contracts exist; end-to-end coverage requires audit. |
| Diagnostics and observability | AureaOS logs, traces, health, crash context, privacy and support bundle | journald/log transport and tracing providers | Desktop persistent log exists; system-wide health model not yet established. |
| Developer/runtime tooling | AureaOS SDK, app API, service diagnostics and compatibility tools | Rust toolchain, Cargo, native build tools | Workspace/toolchain currently tied to Fedora build baseline. |

### 10.4 "Everything passes through AureaOS" — precise interpretation

All first-party applications and AureaOS user-facing system operations must pass through the owning AureaOS domain service and its authorization/policy boundary. No application may bypass Clipboard, audio routing, notifications, power, capture, storage or device policy by directly manipulating privileged backend resources.

External clients remain interoperable through published standards and documented APIs. For example, Wayland clients use Wayland protocols; notification clients may use the freedesktop notification interface; audio clients may connect through the supported audio API. The provider adapter maps those external requests into AureaOS-owned services. AureaOS must not break interoperability to create artificial exclusivity.

Kernel-internal operations and provider implementation details do not all need to be proxied through one central daemon. The owning domain controls the operation and resource boundary; direct calls within a trusted process are acceptable when they preserve that ownership.

### 10.5 Replaceability contract

Every provider boundary that is intended to be replaceable must define:
- AureaOS-owned input/output types and error taxonomy;
- capability discovery and truthful unsupported/unavailable reporting;
- lifecycle, ownership, cancellation and cleanup;
- security identity and authorization handoff;
- concurrency, ordering, timeout and backpressure expectations;
- configuration and state migration behavior;
- compatibility/version policy;
- conformance and integration validation requirements.

Do not create a provider interface solely to claim replaceability. Start with the actual current provider and extract the seam where a second provider or independent test implementation provides real value. Do not leak provider types into domain contracts.

### 10.6 Migration gates

1. **Inventory:** map every runtime dependency, process, service, package, boot hook, native ABI and user-facing operation to its current owner.
2. **AureaOS ownership:** ensure product policy, state and API are owned by the relevant AureaOS domain before replacing a provider.
3. **Adapter isolation:** move provider-specific behavior behind a tested boundary without duplicating the domain manager.
4. **Provider conformance:** demonstrate that the current provider satisfies the AureaOS contract and that a substitute can implement the same contract.
5. **Distribution profile:** create a second deployment profile only when its boot, packaging, security and update requirements can be validated.
6. **Hardware and recovery:** qualify boot, input, graphics, audio, network, storage, suspend/resume, update and rollback on real supported hardware.
7. **Retirement:** remove the old provider only after the replacement path is complete and the rollback/recovery path is proven.

### 10.7 Non-goals and honest limits

- AureaOS does not need to reimplement Linux kernel scheduling, memory management, hardware drivers, UEFI, firmware, TCP/IP or standard protocols to own the product.
- "Control all processes" means AureaOS owns lifecycle and policy for AureaOS services and applications, with visibility into platform services. It does not mean replacing the kernel's process scheduler or forcibly owning unrelated provider processes.
- Fedora cannot be removed merely by changing Cargo features. A second distribution requires a complete deployment, boot, package, security, update and recovery profile.
- No current claim is made that another distribution, init system, audio provider, compositor backend or graphics backend is already supported.
- Keep provider independence proportional to real product requirements. Avoid a universal plugin ABI or abstract interface for every dependency.



## 11. Verified current deployment-provider dependencies

A source inspection of the current Fedora image profile confirms that the distribution boundary is concrete, not theoretical. The following items are **current implementation facts**, not target claims:

| Current mechanism | Evidence in repository | Current provider ownership |
|---|---|---|
| Image package manager and repositories | `tools/iso/fedora/config.xml` | DNF5 and Fedora 45 RPM repositories |
| Image builder and Live filesystem | `docs/architecture/FEDORA-BASE.md`, `tools/iso/build-live-iso.sh` | KIWI NG, dracut KIWI Live and SquashFS |
| Bootloader | `tools/iso/fedora/config.xml` | GRUB2 UEFI |
| Init and system service manager | Fedora image package manifest | systemd |
| Device discovery | Fedora image package manifest | systemd-udev |
| Session and seat integration | `tools/iso/systemd/aurea-desktop.service` | systemd-logind via libseat/logind |
| System/session IPC | Fedora image package manifest | D-Bus broker/daemon |
| Audio server and policy manager | Fedora image package manifest | PipeWire, pipewire-pulseaudio, pipewire-alsa and WirePlumber |
| Network control | Shell startup and `aurea-system-status` | NetworkManager D-Bus integration |
| Bluetooth | Shell startup and `aurea-system-status` | BlueZ service integration |
| GPU/display | Compositor feature manifest and image packages | DRM/KMS, GBM, EGL, Mesa and kernel drivers |
| Clipboard application transport | `aurea-wayland-clipboard/Cargo.toml` | Wayland client protocol adapter (currently uses Smithay Client Toolkit) |
| Color management | `aurea-color/Cargo.toml` | AureaOS ICC service with LittleCMS library provider |
| Storage persistence | `aurea-storage`, `aurea-storage-local` | AureaOS-owned contracts with local filesystem implementation |
| AureaOS graphical session launch | `tools/iso/systemd/aurea-desktop.service` | systemd unit starts `aurea-live-session`; `KillMode=control-group`, `Restart=no` |

### 11.1 What this means for process ownership

Today, systemd starts the AureaOS graphical session and owns the unit/cgroup lifecycle for that session. The Shell runtime then coordinates desktop services and the compositor worker. This is not yet a general AureaOS service supervisor and does not mean AureaOS currently controls every system process.

The target should be an AureaOS-owned **service model and policy** for first-party services: declared dependencies, required/optional status, readiness, health, restart intent, graceful shutdown, resource cleanup and session scope. Initially, the systemd adapter can translate that model into systemd units and scopes. A future init/service-manager provider can implement the same AureaOS service contract if the project later qualifies one.

Do not attempt to replace systemd before the AureaOS service model, boot dependencies, device/session activation, logging, cgroups, security policy, recovery and update integration are all implemented and validated. Kernel process scheduling and cgroup enforcement remain Linux mechanisms; AureaOS expresses the product policy through the provider boundary.

### 11.2 Immediate audit priorities

The next source audit should trace these complete paths end-to-end before any runtime implementation:

1. Boot -> systemd unit -> PAM/logind -> live-session wrapper -> Desktop composition root -> Shell -> compositor.
2. Shell -> PipeWire/WirePlumber -> audio devices -> application streams -> routing/permissions/UI.
3. Shell -> NetworkManager/BlueZ -> command requests -> authorization -> provider -> result events.
4. Application -> Clipboard API -> Clipboard service -> Wayland transport -> compositor/client selection ownership.
5. Application -> notification IPC -> notification service -> policy/history/expiry -> Shell presentation/OSD.
6. Application -> capture request -> user consent -> compositor/portal source -> media/recording pipeline.
7. User action -> AureaOS power service -> logind/kernel interfaces -> suspend/shutdown -> session teardown/recovery.
8. User data -> storage contract -> local backend -> filesystem/volume lifecycle -> backup/update/recovery.

Each path must identify the process boundary, authoritative owner, external provider, API/IPC contract, authorization check, event/command path, resource owner and failure/recovery behavior. This audit becomes the acceptance baseline for the system runtime and provider adapters.


## 12. Input domain: verified Smithay separation map

This section records the source-level audit of the current Input path on `main`. It distinguishes the AureaOS-owned domain logic that already exists from the provider and protocol responsibilities that are still coupled to Smithay. It is an implementation map, not a claim that the migration is complete.

### 12.1 Current ownership and dependency boundary

| Concern | Current source location | Current owner/dependency | Migration destination |
|---|---|---|---|
| Shared device descriptors, kinds, capability snapshots and event lineage | `Aurea-APIs/aurea-desktop-api/src/input/device.rs`, `event.rs` | AureaOS public contract | Keep technology-independent; connection-scoped envelopes carry the authoritative runtime generation and sequence without exposing Linux or Smithay types. |
| Hardware-neutral pointing inventory | `Aurea-Platform/aurea-input/src/registry.rs` | `aurea-input` | Keep as the authoritative device inventory; remove backend handles from all public/domain state. |
| Backend-scoped identity, connection generations and event lineage | `aurea-input/src/identity.rs`, `lifecycle.rs`, `event_sequence.rs`, `registry.rs`; `aurea-desktop-api/src/input/event.rs` | AureaOS Input core and shared API | The registry now owns connection generations, per-generation sequence allocation, immutable event envelopes and stale/out-of-order validation. Next: capture envelopes at the native Linux backend ingress and carry them unchanged across the compositor bridge. |
| Device discovery and capability probing | `aurea-compositor/src/input/pointing/discovery.rs` | Currently Smithay libinput re-exports plus udev/sysfs | Move Linux probing into a dedicated AureaOS Linux Input adapter; keep descriptor classification and capability truth in the Input domain contract. |
| libinput context and seat assignment | `aurea-input-linux/src/session.rs` | Direct `input` 0.9.1 API with AureaOS `LinuxInputSession` interface; active compositor path still uses Smithay | Wire the existing DrmSession through the session interface, then move event-loop registration and raw event conversion into the adapter in controlled steps. |
| Active libinput event source registration | `aurea-compositor/src/server/input.rs` | Still Smithay `LibinputInputBackend` and Smithay Calloop re-export | Replace only after the native adapter has an event source and an AureaOS event conversion path; do not activate two delivery paths simultaneously. |
| Raw event conversion and dispatch | `aurea-compositor/src/server/input/dispatch.rs` | Smithay `InputEvent<LibinputInputBackend>` | Convert provider events into typed AureaOS Input events before the compositor boundary. |
| Physical touchpad settings | `input/pointing/touchpad_settings.rs`, `server/input.rs` | Smithay re-export of libinput device/configuration types | Move physical application into the Linux adapter; keep user settings and capability-aware policy in AureaOS Input. Preserve per-setting Unsupported/Failed reporting. |
| Mouse acceleration | `input/pointer_acceleration.rs` | Smithay libinput Device; policy already calls `MouseAccelerationManager` in `aurea-input` | Keep acceleration policy in `aurea-input`; move only physical libinput calls into the Linux adapter. |
| Live device handles and applied-setting cache | `server/state.rs` | Compositor stores Smithay libinput Device values in mouse/touchpad maps | Move live handles and applied-state cache to the Linux adapter. Compositor must not retain provider device objects. |
| Keyboard, pointer, touch and gesture delivery | `server/input/dispatch.rs`, `compositor/pointer.rs` and related compositor modules | Smithay backend event types plus Smithay seat/protocol handles | Compositor retains Wayland seat/protocol delivery temporarily; its input entry points consume AureaOS-owned event payloads, not Smithay backend traits. |
| Tablet pen delivery and removal cleanup | `compositor/tablet.rs`, `input/pointing/tablet_tools.rs` | AureaOS-owned `AureaTabletToolDescriptor` and registry; Smithay tablet seat/protocol plus raw libinput event adapter remain at the boundary | Keep hardware identity, capability snapshots, ownership, proximity, buttons and calibrated position in AureaOS types; convert only for tablet-v2 seat calls. |
| Tablet pad | Discovery and device-removal inventory paths | Device may be classified/inventoried; Smithay 0.7 path does not expose verified pad event delivery | Do not advertise live pad buttons/rings/strips until a real provider event path and protocol delivery are implemented and verified. |
| Session pause/resume | `server/input.rs`, session event handling and `WaylandState.session_active` | libseat/DRM session lifecycle and compositor event filtering | Make session epoch/active state explicit at the Input service boundary; stop dispatch while inactive, invalidate stale queued events, and reapply physical profiles on activation. |

### 12.2 Event inventory that the new contract must preserve

The current dispatch path handles or explicitly observes these event families. A replacement must preserve their payloads and ordering; it must not collapse them into a generic string/event blob.

| Event family | Current behavior to preserve | Contract requirements |
|---|---|---|
| Device lifecycle | DeviceAdded/DeviceRemoved; register/restore settings; cleanup pressed state before inventory removal | Device instance identity, descriptor/capability snapshot, generation, connect/reconnect/disconnect ordering. |
| Keyboard | Key code, pressed/released state and event timestamp are delivered to compositor keyboard handling | Key code namespace, state, monotonic timestamp, device instance and session epoch. |
| Pointer motion | Accelerated and unaccelerated relative deltas; per-device settings refresh; motion tracking | Both delta forms, timestamp, device instance; preserve high-frequency ordering. |
| Absolute pointer motion | Device-specific absolute coordinates transformed against assigned output extent | Explicit normalized coordinates and source extent/coordinate-space metadata; output mapping remains AureaOS policy. |
| Pointer buttons | Physical button code, pressed/released state, mapping and observed auxiliary-button capability | Preserve physical code and state; mapping belongs to AureaOS policy; never coalesce or drop transitions. |
| Pointer axis/scroll | Horizontal/vertical amounts, v120 values, source and relative direction; high-resolution capability observation | Optional axes, high-resolution increments, source, direction and timestamp. Preserve raw sample separately from transformed client delivery. |
| Touchpad gestures | Swipe, pinch and hold begin/update/end, finger count, deltas, scale, rotation and cancellation | Typed gesture variants, per-device identity, begin/update/end ordering, cancellation semantics and timestamp. |
| Touchscreen/touch | Down, motion, up, cancel and frame; slot and output-transformed coordinates | Slot/contact identity, coordinate space, timestamp and frame boundary. Do not drop down/up/cancel/frame lifecycle. |
| Tablet tool/pen | Proximity, axis, tip and button; stale tool events rejected after device removal | Tool identity, proximity state, position, pressure/tilt/distance/rotation where actually exposed, tip/button state and timestamp. Preserve tool cleanup. |
| Switches | Switch kind and state are observed/logged; policy is assigned to session/power layer | Typed switch kind/state and device identity; route policy to owning session/power service rather than implementing it in the compositor. |
| Capability changes | Registry publishes descriptor refreshes and observed pointer capabilities | Explicit capability snapshot/change event; never infer unsupported hardware features from model metadata alone. |

Unknown or unsupported provider events must be handled deliberately and observably. The current wildcard match is not a license for the new contract to silently discard event families that the product intends to support.

### 12.3 Identity and stale-event correction

The public `InputDeviceId(u64)` remains a session-scoped lookup key derived from the current kernel input sysname; it is not the identity of one physical connection. The registry now uses the shared `BackendInstanceId`, `DeviceRuntimeKey`, `DeviceInstanceId` and `DeviceLifecycleManager` as the authoritative connection-generation identity.

The shared API now defines immutable `InputEventEnvelope<T>` values carrying the captured device instance, per-connection sequence, optional frame identifier and typed payload. `PointingDeviceService` owns one sequencer per active connection, stamps events with the current generation, and rejects envelopes from stale generations or non-increasing delivery order. Disconnect removes the sequencer; reconnect creates a new generation and a fresh sequence.

**Integration boundary:** these are implemented source-level Input-core primitives and registry tests. The live Smithay/libinput dispatch path has not yet been converted to carry envelopes end-to-end. Until that bridge is migrated, do not claim that every queued backend event is already protected by the new lineage contract. The next step is to capture and preserve the envelope at the Linux-adapter ingress, then validate it at the compositor handoff.

Persistent physical identity remains privacy-preserving and separate from transient runtime identity. Existing settings/controller APIs continue to use their established session/device keys until a separately reviewed compatibility migration is implemented.

### 12.4 Native event-source foundation

`aurea-input-linux` now exposes `LinuxInputBackend`, which owns the direct `input::Libinput` context and implements Calloop `EventSource` without Smithay backend types. It dispatches native `input::Event` values to its registered callback. The compositor still needs an AureaOS-owned event normalizer and must capture the event-lineage envelope at this ingress before an event is handed to compositor policy. The native source is not yet registered by the active runtime; the Smithay source remains the sole active delivery path.

### 12.5 Target component boundary

The first implementation is now a separate `aurea-input-linux` platform crate. Its initial source boundary creates a direct libinput context and delegates device open/close to an AureaOS `LinuxInputSession` implementation. It deliberately does not yet register an event source or replace the active Smithay path:

```text
Linux kernel input devices
        |
        v
native libinput + udev + session/device-access adapter
        |
        v
AureaOS Input Linux backend
  - device discovery and physical identity evidence
  - live device handles and configuration application
  - raw libinput event conversion
  - provider lifecycle and session pause/resume
        |
        v
AureaOS Input contracts and domain service
  - device instance lifecycle and capabilities
  - typed input event stream
  - user settings and device policy
  - capability-aware apply reports
        |
        v
Aurea Compositor input bridge
  - coordinate/output policy
  - focus and seat routing
  - Wayland protocol serials and delivery
        |
        v
Wayland clients
```

The neutral Input core must not depend on Smithay, libinput, udev or Wayland. The Linux adapter may depend on the native libinput/udev APIs and Linux session/device-access contracts. The compositor may continue to use Smithay for Wayland server/seat protocol delivery until those responsibilities have their own verified AureaOS implementation.

The adapter should begin in the same compositor process/thread boundary if that is what the existing event loop requires. A new process, IPC daemon or generic event bus is not justified by this first migration. Introduce a process boundary only for a demonstrated privilege or isolation requirement.

### 12.6 Queue, ordering and session semantics

The event handoff must define its semantics before implementation:
- preserve ordering per device instance and event stream;
- never silently drop key/button transitions, touch lifecycle, gesture boundaries, tablet proximity/tip/button transitions or device lifecycle events;
- motion/axis coalescing is permitted only where the consumer semantics explicitly allow it and must not cross button/contact/frame boundaries;
- use bounded queues with an explicit overload policy; high-frequency motion must not block the hardware event loop or cause unbounded memory growth;
- carry monotonic provider timestamps and a session epoch; convert to Wayland timestamp units only at the protocol boundary;
- on session pause, stop forwarding events and invalidate stale queued input; on resume, restore device configuration and accept only the new active epoch;
- physical settings commands are acknowledged with per-capability results, including Unsupported and Failed; a requested setting must never be reported as applied merely because it was stored.

### 12.7 Migration gates

1. **Contract gate — source foundation implemented:** immutable event lineage, per-connection sequencing, generation validation and registry-level stale/out-of-order rejection are present and have focused source tests. End-to-end backend capture is not yet complete.
2. **Provider foundation — source boundary present:** `aurea-input-linux` is in the workspace and creates a direct libinput context through the `LinuxInputSession` contract. The compositor now implements `LinuxInputSession` through a clone of the existing `LibSeatSession`, preserving libseat open/close bookkeeping. Creating and activating the native context from this adapter, event-loop source, device discovery/configuration migration and event conversion remain pending.
3. **Provider gate — pending:** prove device discovery, capability reporting, configuration and event conversion against the existing libinput behavior.
4. **Parallel observation gate:** compare old and new normalized events on real hardware without delivering duplicate events to the Wayland seat.
5. **Compositor handoff gate:** switch the compositor to AureaOS event types while retaining Smithay only for protocol delivery; preserve all cleanup and resume behavior.
6. **Retirement gate:** remove Smithay libinput backend features and Smithay input imports only after hardware validation of keyboard, mouse, touchpad, touchscreen, pen/tablet, hotplug and VT/session switching.
7. **Capability honesty gate:** tablet pad controls and any other unsupported hardware features remain unavailable until their complete event and protocol paths are implemented and verified.

No active Smithay input path has been removed. The native context/session boundary is present as a separate crate, and the compositor has a libseat-backed implementation of its device-access contract. The native context is not yet instantiated by the active runtime and is not a replacement backend. Continue by implementing the DrmSession adapter and then a native Calloop event source, without switching the active input path in one step.

### 12.8 First normalized event contract

The shared desktop API now defines a provider-independent `InputEvent` payload for the first keyboard/pointing vertical slice:

- keyboard key transitions preserve the physical key code, pressed/released state and monotonic timestamp;
- relative pointer motion preserves accelerated and unaccelerated deltas;
- pointer button transitions preserve the physical button code and state;
- pointer-axis samples preserve optional horizontal/vertical values, optional v120 high-resolution units, source and per-axis direction.

Timestamps use an explicit microsecond wrapper and remain monotonic provider time; they are not wall-clock timestamps or Wayland serials. Physical codes retain the Linux input-event namespace at the Linux adapter boundary and must not be interpreted as keysyms. The payload is technology-independent and contains no libinput or Smithay types.

This is a contract foundation only: `LinuxInputBackend` still emits raw `input::Event` values. Conversion into these variants, ingress device-instance capture, sequence allocation and end-to-end envelope delivery are not yet wired. Touch, gesture, absolute motion, tablet and switch payloads remain subsequent contract work; do not silently map them into these first four variants.

### 12.9 Native keyboard and relative-pointer normalization

The Linux adapter now exposes `normalize_event`, which converts the libinput 0.9.1 keyboard-key, relative-pointer-motion and pointer-button variants into the corresponding AureaOS `InputEvent` payloads. It preserves provider microsecond timestamps, physical key/button codes, press/release state, accelerated motion and unaccelerated motion. The adapter depends on `aurea-desktop-api` for the neutral contract; the neutral API itself does not depend on libinput.

This is deliberately a partial normalizer. Device add/remove, absolute motion, pointer-axis/scroll, touch, gesture, tablet and switch events currently return `None` and must receive explicit typed handling before this function can be used as a complete replacement for the existing dispatch path. This change does not register the native backend in the live compositor and does not attach `DeviceInstanceId` or `InputEventSequence`; ingress identity/lineage and a no-loss event routing strategy remain required before switching delivery.

### 12.10 AureaOS keyboard layout selection service

The neutral `aurea-input` core now provides `KeyboardLayoutService`, an implementation of the public `KeyboardLayoutManager` contract. It owns a validated catalogue supplied by the platform, the active user selection and subscriber notifications. Locale matching produces a non-binding suggestion only; it never changes the active layout automatically. The service rejects an initial or selected layout that is absent from the supplied catalogue and does not claim that a layout is installed merely because it is a known country/language code.

The service intentionally does not compile or apply XKB keymaps. The platform adapter must enumerate the layouts actually installed on the system, while the compositor adapter remains responsible for applying a selected keymap and reconciling modifier/lock state. The existing Smithay-backed keyboard path remains active until that adapter is connected and validated. This is a source-level service implementation; build, unit-test and hardware validation have not yet been run for this change.

### 12.11 XKB availability validation at the Linux platform boundary

The Linux input adapter now exposes `validate_xkb_layout`. It asks the installed system `libxkbcommon` rules/data to compile the requested layout and optional variant into a temporary keymap, then releases the temporary XKB objects. This makes a layout selection verifiable against the actual platform installation instead of assuming that a syntactically valid code is installed.

This operation validates only: it does not change the active keyboard, persist a preference, enumerate all installed layouts, or depend on Smithay. The compositor remains responsible for applying a validated selection through the current Wayland keyboard adapter. Build and runtime validation against the target image remain pending.


### 12.12 Installed XKB layout catalogue discovery

The Linux platform adapter now exposes `parse_xkb_layout_catalogue`, which reads the XKB rules XML selected by the platform image and produces AureaOS `KeyboardLayoutInfo` entries for each declared base layout and variant. It validates identifiers through the neutral `KeyboardLayoutId` contract, drops malformed/unnamed entries, sorts the user-facing catalogue and removes duplicate identifiers.

The parser accepts XML content supplied by its caller rather than assuming a Fedora-specific filesystem path. Platform packaging is responsible for locating and supplying the appropriate XKB rules document. XKB's ISO 639 identifiers are not mislabeled as BCP-47 language tags; language metadata remains unset until a correct mapping source is provided. The resulting catalogue can be passed to `KeyboardLayoutService`; applying a selection and persistence are still separate steps. No build or test run is claimed for this source change.


The loader now also accepts an explicit rules-file path selected by the platform image and reports filesystem failures separately from malformed or empty catalogues. A validated loader filters parsed entries through the native `libxkbcommon` keymap compiler, so the UI catalogue contains only entries that can actually produce a keymap on the running installation. No distribution-specific path is embedded in the Linux adapter.

Parser tests cover base layouts, variants, malformed/empty input and conservative language metadata. They are authored but have not yet been executed. This still does not wire the service to the live compositor; keymap application remains a separate integration gate.


### 12.13 Native XKB catalogue bootstrap into AureaOS input core

The Linux adapter now exposes `create_keyboard_layout_service`. Given an explicit platform-selected XKB rules path and an initial `KeyboardLayoutId`, it loads the catalogue, filters entries through the installed `libxkbcommon` compiler, and constructs the hardware-neutral `aurea_input::KeyboardLayoutService`. Bootstrap errors distinguish catalogue discovery/validation failures from an unavailable or invalid initial service selection.

This joins the native platform catalogue to AureaOS-owned selection state without moving layout policy into Fedora or Smithay. It does not yet subscribe the compositor to selection changes or apply them to the live Wayland keyboard. The existing Smithay keyboard path therefore remains the active delivery and keymap application path until the next integration gate.


## 13. Smithay footprint audit — current source findings

This section records the next source-level audit pass. It supplements older migration notes above; where an older paragraph describes a previous integration stage, the current source and the findings below take precedence. No removal or completion is implied by this inventory.

### 13.1 Dependency scope

The current workspace contains three distinct dependency surfaces:

| Component | Current dependency | Actual role | AureaOS owner and direction |
|---|---|---|---|
| `aurea-compositor` | Smithay git dependency, pinned in its manifest | Server-side Wayland protocol delegation, seat/input integration, desktop/surface helpers, DRM/KMS/session integration and GLES/EGL rendering adapters | Split by domain ownership: compositor/server, Input, Session/Platform, Video and Renderer. Do not reproduce Smithay's crate or trait structure. |
| `aurea-wayland-clipboard` | `smithay-client-toolkit` 0.20 | Client-side standard Wayland data-device protocol adapter | Clipboard owns data-transfer policy; a small native Wayland client transport uses `wayland-client` and the standard protocol. |
| `aurea-terminal-wayland` | `smithay-client-toolkit` 0.20 | Terminal Wayland client connection, registry, seat, keyboard, pointer, xdg-shell, SHM and cursor-shape handling | Terminal owns its application behavior and presentation; a narrowly scoped native Wayland client host uses standard client protocol bindings. |

Smithay Client Toolkit (SCTK) is a separate client-side toolkit, not the Smithay compositor crate. It is nevertheless part of the same removal objective: no AureaOS component should depend on either package when the migration is complete.

The root workspace has no reason to introduce a new universal Wayland client framework. The Clipboard adapter and Terminal host have different ownership and lifecycle needs; they may share only small, proven transport utilities if a real common requirement is demonstrated.

### 13.2 Compositor server-side usage clusters

The source search identifies these clusters. They are responsibilities to assign, not a proposed one-for-one replacement list.

| Current source cluster | Smithay involvement observed | Domain owner | Design direction |
|---|---|---|---|
| `compositor.rs`, `compositor/pointer.rs`, `compositor/tablet.rs`, `compositor/touchscreen.rs` | Seat state, pointer/touch/tablet handles, input event traits, protocol helper state and geometry types | Input owns device semantics and event policy; Compositor owns focus, surface targeting and protocol delivery | Define the handoff around AureaOS input events and compositor-owned focus/serial state. Keep physical-device policy out of Wayland resource types. |
| `server/seat.rs`, `server/client.rs`, `server/selection.rs`, `server/output.rs`, `xdg_shell.rs`, `compositor/fractional_scale.rs` | Delegate macros and Smithay protocol handlers for seat, compositor, data-device, output, XDG shell and fractional scale | Compositor / Wayland server | Organize by protocol behavior and resource lifecycle. Use generated Wayland protocol bindings and direct server APIs; do not copy delegate macros into AureaOS. |
| `server/shm.rs`, `server/udev_events.rs`, `server/session_events.rs`, `server/gles_lifecycle.rs` | DMA-BUF, Udev, session, device and renderer integration | Platform Session, Video and Compositor server | Separate device/session mechanics from protocol resource handling and display policy. |
| `drm/device.rs`, `drm/surfaces.rs`, `drm/smithay_output.rs`, `server/smithay_output_lifecycle.rs` | DRM session/device/surface/presenter types and output lifecycle | Video / Session / Renderer | Define output and presentation lifecycle from AureaOS requirements. Keep kernel DRM/KMS and Mesa as substrate. |
| `gles/*`, `render/*`, `renderer/*` | Smithay renderer, texture, surface and geometry APIs in drawing and capture paths | Aurea Renderer; Compositor supplies scene description | Establish a renderer-neutral scene/frame contract only where the current consumers require it. Renderer owns GPU resources and frame execution. |
| `window_manager/*`, `render/surface_tree.rs`, `render/surface_composition.rs` | Smithay Window, WlSurface, PopupManager and surface tree helpers | Compositor | AureaOS owns window identity, lifecycle, stacking, popup/focus policy and surface-tree semantics. Standard Wayland resources remain protocol objects at the server edge. |

This table deliberately does not prescribe a matching list of AureaOS traits. The same source file may currently mix responsibilities from multiple domains; those responsibilities should be separated according to state ownership and lifecycle, not by mechanically moving files.

### 13.3 Existing AureaOS assets to preserve

- `aurea-input` is hardware-neutral and has no Smithay/libinput/Wayland dependency in its manifest. Its device lifecycle, keyboard layout, pointing, gesture, touch and calibration managers remain the Input domain foundation.
- `aurea-input-linux` already depends directly on libinput, udev and Calloop and contains the Linux provider boundary. Preserve it; do not create a second Linux input backend.
- `aurea-desktop-api` already contains technology-neutral application and desktop contracts. Do not move Wayland resource handles or provider-specific types into this shared API.
- `aurea-wayland-clipboard` already centralizes the Clipboard data-device transport rather than allowing Terminal UI code to own Clipboard policy. Preserve that ownership while removing SCTK.
- `aurea-terminal-core`, `screen`, `runtime`, `app` and `view` are independent of the Wayland host. Preserve Terminal behavior while replacing only its client transport and event integration.
- `aurea-compositor` already contains AureaOS-owned output, frame, GPU, render-scene, window-management and input-policy modules. Their current Smithay dependencies must be inspected at the call-site level before deciding which contracts belong to Compositor, Video or Renderer.

### 13.4 Migration order based on ownership, not Smithay's module tree

1. **Freeze new coupling:** no new Smithay or SCTK types in AureaOS-owned contracts, service crates or new feature work.
2. **Finish the dependency inventory:** record each direct/transitive dependency, import cluster, runtime consumer, resource owner and behavior. Include generated protocol crates and lockfile edges.
3. **Stabilize service contracts:** ensure Input, Session, Video and Renderer communicate through existing AureaOS contracts or narrowly defined additions. Do not create a generic event bus or universal resource manager.
4. **Separate client toolkit use:** inspect Clipboard and Terminal transport needs independently. Replace SCTK with direct standard Wayland client APIs without moving Clipboard policy into Terminal or creating a clone of SCTK.
5. **Separate server ownership:** migrate protocol resource lifecycles and compositor behavior according to Wayland standards and AureaOS state ownership.
6. **Separate Video and Renderer:** move device/session/output/presentation ownership into the appropriate AureaOS domains while retaining Linux DRM/KMS, GBM, EGL and Mesa as platform mechanisms.
7. **Retire all Smithay dependencies:** only after no source, manifest, generated binding, test or runtime path uses Smithay/SCTK.

### 13.5 Explicit design prohibition

AureaOS must not create:
- a single replacement crate that mirrors Smithay's backend/desktop/renderer/wayland module tree;
- a parallel set of traits that reproduce Smithay's public traits under AureaOS names;
- a universal compositor manager that owns Input, Video, Session and Renderer state;
- a general client toolkit solely to replace SCTK if the two actual client consumers can use focused native protocol code;
- placeholder protocol managers or empty adapters counted as migration progress.

The design target is a set of independently understandable AureaOS services whose boundaries are justified by real state, policy, lifecycle and consumers. Some services may use standard Wayland or Linux protocol bindings directly; that does not make those standards the owners of AureaOS policy.


## 14. Video, Renderer and Session — resource ownership audit

The following findings are based on the current `main` source in `drm/device.rs`, `drm/surfaces.rs`, `drm/smithay_output.rs`, `gles.rs`, `gpu.rs`, `renderer.rs`, `server/session.rs`, `server/session_events.rs`, `server/gbm_lifecycle.rs`, `server/gles_lifecycle.rs` and `server/state.rs`.

### 14.1 Current authoritative state

The Wayland server state currently holds these parallel registries:

| State in `WaylandState` | What it owns today | Ownership concern |
|---|---|---|
| `drm_devices: DrmDeviceManager` | Open DRM device wrappers and their Smithay device/notifier objects | Device access is session-scoped, but the object type and notifier lifecycle are Smithay-owned. |
| `drm_surfaces: HashMap<DrmNode, DrmSurfaceManager>` | Native KMS surface ownership and CRTC allocation bookkeeping | Registry is AureaOS code, but each surface is a Smithay `DrmSurface`; the native handles and recovery record use Smithay re-exported DRM control types. |
| `smithay_outputs: SmithayOutputRegistry` | Active output presenters and associated state | Presenter and presentation lifecycle remain explicitly Smithay-owned. |
| `gbm_devices: GbmDeviceManager` | GBM device allocators associated with DRM nodes | Manager is AureaOS code, but allocator objects and DRM FD wrappers come from Smithay re-exports. |
| `gles_backends: HashMap<DrmNode, GlesBackend>` | EGL display, GLES renderer and GBM ownership references | The wrapper is AureaOS code; all actual EGL/GLES renderer objects are constructed through Smithay. |
| `session_active: bool` | Current session-active flag | A single boolean does not express session generation, transition identity or ownership of all opened resources. |
| `gpu_manager: GpuManager` and `udev_device_ids` | GPU inventory/selection metadata and DRM-node-to-path association | This is useful AureaOS policy state; it should not be collapsed into the resource registry. |

The server currently coordinates these owners. That does not make the server the correct long-term owner of GPU inventory, session device access, KMS surfaces and renderer resources.

### 14.2 Lifecycle facts and ordering

The existing session-pause path in `server/session_events.rs` performs a significant ordered teardown:

1. Cancel pending display-configuration transactions.
2. Clear the active Smithay output presenter registry.
3. Disable and clear native KMS surfaces still owned by `DrmSurfaceManager`.
4. Drop the now-empty native surface registries.
5. Drop GLES backends after KMS presenters/surfaces are disabled.
6. Release GBM devices after the renderers.
7. Refresh linux-dmabuf feedback.
8. Close session-managed DRM descriptors through the libseat session.

The code explicitly preserves failed surface cleanup ownership rather than discarding resources after a failed KMS disable. Device removal is a separate path: once Udev confirms physical removal, userspace references are released without attempting further KMS disable ioctls.

These are valuable AureaOS lifecycle semantics and must be preserved. The migration must not flatten them into a generic `shutdown()` call or rely on Rust drop order alone where the kernel requires explicit KMS disable and libseat close ordering.

### 14.3 Concrete ownership defects in the current boundary

- `DrmDevice` directly stores `smithay::backend::drm::DrmDevice` and `DrmDeviceNotifier`. It also exposes Smithay device references and wraps Smithay's session trait. This means the AureaOS device manager cannot yet own a provider-neutral DRM device lifecycle.
- `ManagedDrmSurface` stores `smithay::backend::drm::DrmSurface`; `DrmSurfaceRecovery` stores Smithay-re-exported DRM control handles/modes. The CRTC ownership map is AureaOS-owned, but the surface resource is not.
- `GlesBackend` is named and scoped as an AureaOS backend, but its `GbmDevice`, `DrmDeviceFd`, `EGLDisplay` and `GlesRenderer` are all Smithay types. The wrapper currently centralizes lifetime rather than owning the graphics implementation.
- `RenderTarget` in `renderer.rs` exposes `smithay::utils::Transform`. This is a Smithay type leak through a nominally backend-independent AureaOS rendering interface. Replace it with a small AureaOS-owned output transform value derived from actual compositor needs; do not expose Smithay geometry utilities in public render contracts.
- `drm/output.rs` stores native DRM connector/mode handles through Smithay re-exports. These are Linux DRM ABI values, not Smithay policy; use direct DRM control bindings at the platform edge and translate into AureaOS descriptors.
- The compositor's `GpuManager` is already deliberately limited to inventory and selection metadata. Keep it separate from opening devices and constructing renderers.

### 14.4 Correct ownership direction

| Domain | Owns authoritative state and policy | Consumes / provides |
|---|---|---|
| Session | Seat/session identity, active generation, device-access permission, pause/resume transitions and revocation | Grants/revokes access to platform device adapters; does not own output policy or renderer internals. |
| Video | GPU/device inventory, connector identity, output topology, modes, capabilities, hotplug and display configuration policy | Uses DRM/KMS provider operations and publishes AureaOS output state. |
| Renderer | GPU context/device association, render resources, supported formats, frame execution and renderer lifecycle | Consumes compositor scene/frame requests and Video-owned presentation targets. |
| Compositor | Surface/window state, scene composition, focus, protocol state and mapping between logical outputs and client surfaces | Requests frames and consumes Video output state; does not own DRM file descriptors or libseat handles. |
| Linux platform adapters | Native FD/ioctl/event mechanics for libseat, DRM/KMS, GBM and EGL | Implement focused provider operations; they do not own AureaOS display policy. |

These are ownership boundaries, not instructions to create five new crates immediately. First separate the state and call paths already present. A crate or process boundary is justified only when the code and lifecycle actually need it.

### 14.5 First extraction sequence

1. Remove Smithay types from AureaOS-owned contracts first, starting with `RenderTarget::transform`; use an AureaOS-owned transform enum/value and convert only at the rendering/provider edge.
2. Stop depending on Smithay re-exports for Linux DRM control types. Add the direct DRM control dependency already implied by the platform implementation, and keep native handles inside the DRM adapter.
3. Define Session's device-access lifecycle around an explicit active generation and revocation semantics. Keep libseat as a provider; do not copy Smithay's Session trait.
4. Define the Video-owned DRM device and KMS surface operations from the actual operations AureaOS needs: discover, open under active session, query capabilities/connectors, create/configure/disable surfaces, receive page-flip events, and release after confirmed removal.
5. Define Renderer-owned GBM/EGL/GLES resources and frame submission around AureaOS scene/frame inputs. Do not copy Smithay's allocator, renderer or element type hierarchies.
6. Migrate one real output lifecycle end-to-end, including pause/resume, failed modeset rollback, unplug and resource release. Only then retire the corresponding Smithay path.

No code dependency was removed in this audit pass. In particular, do not remove the Smithay feature flags or package until the active presenter, event notifier, device lifecycle, Wayland protocol dispatch and GLES path have working AureaOS-owned implementations and have been validated on hardware.


### 14.6 Expanded transform audit — do not make a local-only type swap

A deeper reference search shows that the Smithay transform leak is broader than `RenderTarget`:

- `output.rs` stores `smithay::utils::Transform` in the authoritative `DisplayOutput` model and exposes it through `transform()` / `set_transform()`.
- `output/manager/configuration.rs` exposes the Smithay transform in `OutputConfiguration`.
- `output/manager/geometry.rs`, `render/geometry.rs`, touchscreen coordinate mapping, surface/output reconciliation, desktop artwork and several GLES drawing modules consume the same transform values.
- Render-scene snapshots also carry the Smithay transform in touchscreen calibration output state.

Therefore changing only `RenderTarget` would either leave the real ownership leak in place or force an awkward conversion back into Smithay at the next call site. The correct migration unit is the output-orientation value and its geometry semantics across the AureaOS output model.

The next transform change must:
1. Introduce an AureaOS-owned eight-value output/buffer orientation type with explicit normal, quarter-turn, half-turn and mirrored variants.
2. Move the transform field and configuration contract in `DisplayOutput` / `OutputConfiguration` to that type.
3. Update logical-dimension, surface-geometry, touchscreen and rendering calculations to consume the AureaOS type.
4. Keep conversion from Wayland protocol transform enums or any remaining transitional Smithay adapter values at the narrow protocol boundary only.
5. Update focused geometry/configuration tests to use AureaOS values and preserve all eight mappings.

This is a correction to the narrower first proposal in section 14.5: the first useful extraction is the **output-orientation domain value**, not a one-field edit to `RenderTarget`. No source code was changed in this audit pass, because a local-only change would create a misleading boundary and risk inconsistent geometry.
