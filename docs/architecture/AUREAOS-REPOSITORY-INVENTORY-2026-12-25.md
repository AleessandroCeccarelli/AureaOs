<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Repository Inventory — 25 December 2026

**Status:** source-tree inventory, not a build or runtime audit.
**Reference:** `main` at `43219ef708e503021982ad44bf7a0e3e452ea418`.
**Scope:** all tracked paths in the recursive Git tree, all 40 Cargo manifests, and targeted source inspection of platform services, desktop composition, Shell, Clipboard, notifications and Terminal.

## 1. Executive finding

The repository contains substantial AureaOS-owned Rust domain code, but it does not currently contain a functioning compositor or a complete integrated Wayland desktop session. The old compositor implementation is gone. The next engineering task is not to write a replacement immediately: it is to reconcile stale composition roots and service contracts, then implement the missing Wayland server/surface path and renderer as small, independently owned services.

This inventory distinguishes:
- **Present:** source and manifest exist.
- **Source-defined:** behavior and types are implemented in source.
- **Connected:** a production consumer path is visible in current source.
- **Verified:** a build, test or hardware check was actually run against this revision.

No behavior is called verified by this document.

## 2. Repository snapshot

- Recursive Git tree: 4,151 tracked files; GitHub reported `truncated=false`.
- Cargo manifests: 40.
- Root `Cargo.lock`: absent.
- Compositor crate: exactly `Cargo.toml`, `README.md`, `src/lib.rs`; no implementation modules.
- No tracked path name containing the removed framework's name was found in the tree.
- No build, test, CI, ISO build or hardware validation was run for this inventory.

### Workspace distribution

| Area | Crates | Main responsibility |
|---|---:|---|
| `Aurea-APIs` | 13 | Shared domain contracts and reusable service/client APIs |
| `Aurea-Platform` | 13 | Session, input, Wayland, DRM/KMS, runtime and platform adapters |
| `Aurea-Shell` | 1 | Desktop Shell |
| `Aurea-Terminal` | 7 | Terminal core, VT, screen, runtime, completion, app and Wayland presentation |
| `components` | 6 | Desktop composition, Human Interfaces, media, panel raster and intelligence host |
| **Total** | **40** | |

## 3. Platform services — source inventory

### 3.1 Aurea Wayland

**Path:** `Aurea-Platform/aurea-wayland`
**Source:** `src/lib.rs`, `src/socket.rs` (2 Rust source files).
**Manifest:** `wayland-server`, `wayland-protocols`, `calloop`.

Current source exports socket-name validation and a client-count constant. The inspected library root does not register a Wayland display, globals, clients, seats, surfaces, buffers, xdg-shell roles or protocol resource lifecycle.

**Assessment:** manifest-level Wayland server dependencies are present, but the inspected implementation is a socket utility, not a Wayland server service. This is the largest missing platform foundation.

**Required next work:** inventory desired standard protocols and define focused owners for display/client lifecycle, seat/input delivery, surface state, buffers, subsurfaces and popup roles. Keep these out of the window-policy service.

### 3.2 Aurea DRM

**Path:** `Aurea-Platform/aurea-drm`
**Source:** identity, registry, mode-transition and resource modules (5 Rust source files).
**Manifest:** no external dependencies.

Source defines stable DRM device identity, device registry information, connector/CRTC/plane/framebuffer identifiers, display modes, resource snapshots and mode-transition state.

**Assessment:** a useful technology-neutral identity/resource contract layer is present. It does not itself open devices or execute DRM operations.

**Boundary:** preserve this as the domain model and avoid putting ioctl/device-handle ownership here.

### 3.3 Aurea KMS

**Path:** `Aurea-Platform/aurea-kms`
**Source:** 16 Rust modules covering atomic properties, device lifecycle, GBM, Linux device/atomic/events/framebuffer/resources/mode blobs, outputs, routes, page flips, presentation and transactions.
**Manifest:** depends on `aurea-drm`, `drm`, `gbm`, `calloop`.

Source includes direct Linux DRM device wrappers over session-supplied descriptors, atomic request construction/commit, kernel event handling, GBM management, framebuffer abstractions, page-flip routing, presentation sequencing and mode transactions.

**Assessment:** this is the most developed display execution layer found in the inspected source. However, the crate combines hardware-neutral transaction/presentation state and Linux UAPI execution in one package. The manifest also makes GBM a direct dependency of KMS.

**Required next work:** map actual ownership of device descriptors, GBM allocations, framebuffer IDs, output lifecycle, atomic commit and page-flip events. Decide whether Linux ioctl/GBM code should be a narrow internal module or a separate adapter crate; do not split solely for naming.

### 3.4 Aurea Session

**Path:** `Aurea-Platform/aurea-session`
**Source:** device, error, event and session modules (5 Rust source files).
**Manifest:** `libseat`, `rustix`.

Source opens a libseat seat, translates enable/disable events, mediates device opening, retains libseat registrations, duplicates descriptors and exposes close/cleanup operations. The source also declares a Calloop event-source method.

**Finding:** `session.rs` refers to `calloop::generic::Generic`, but `aurea-session/Cargo.toml` does not declare `calloop`. Rust dependencies are not inherited from another crate. This is a manifest/source inconsistency and a likely direct compilation blocker; it was not confirmed by running a build.

**Required next work:** decide whether Calloop integration belongs in this crate or in a runtime adapter, then align source and manifest during the implementation phase.

### 3.5 Aurea Input core

**Path:** `Aurea-Platform/aurea-input`
**Source:** 20 domain modules plus a unit test.
**Manifest:** depends on `aurea-desktop-api` only.

Source includes device identity, event sequencing/clock, lifecycle, keyboard identification/layout/seat, mouse, acceleration, buttons, scrolling, touchpad/gestures, touchscreen contacts/calibration, tablet and tablet-pad managers.

**Assessment:** the intended hardware-neutral boundary is reflected in the manifest and source. This crate should remain free of libinput, udev, Wayland object and kernel descriptor types.

**Required next work:** inspect every public contract and map its producer/consumer. In particular, verify that keyboard physical identity is distinct from layout symbols and that tablet-pad events have a complete producer and client-delivery path.

### 3.6 Aurea Input Linux adapter

**Path:** `Aurea-Platform/aurea-input-linux`
**Source:** 15 modules covering backend, discovery, ingress, device registry, normalization, lifecycle, session access, keyboard geometry/layout/XKB, touchpad settings and tablet-pad descriptors.
**Manifest:** depends on `aurea-input`, `aurea-session`, Rust `input` bindings, udev, Calloop and supporting crates.

Source creates a native libinput context, registers its FD with Calloop and translates provider events into AureaOS event envelopes. It also contains keyboard layout catalogue and XKB compilation helpers.

**Assessment:** this is a real platform adapter, not a compositor dependency. The Rust package `input` is the libinput binding. Do not remove it merely because its package name is generic.

**Required next work:** map the lifecycle from Aurea Session to libinput context, device discovery, event normalization, Aurea Input policy and eventual Wayland seat delivery. Ensure that layout policy is not duplicated between Shell, Input and Linux adapter.

### 3.7 Aurea Windowing

**Path:** `Aurea-Platform/aurea-windowing`
**Source:** 12 modules including geometry, identity, lifecycle, manager, model, workspace, stacking/focus state and geometry/placement/relocation/snap submodules.
**Manifest:** no external dependencies.

Source defines protocol-independent window records, snapshots, geometry, state, workspaces, stacking and focus.

**Assessment:** the domain boundary is sound in principle and intentionally independent of Wayland, rendering and Linux input.

**Missing connection:** no current compositor exists to translate Wayland toplevel lifecycle and configure/acknowledge events into Windowing operations.

### 3.8 Aurea Runtime

**Path:** `Aurea-Platform/aurea-runtime`
**Source:** 11 implementation modules and unit tests covering service IDs, registration, lifecycle, dependency ordering, startup, rollback and shutdown.
**Manifest:** no external dependencies.

Source defines a generic service registry/runtime with required/optional dependencies and ordered startup/shutdown.

**Assessment:** lifecycle orchestration primitives exist. The inventory has not established that the production desktop composition root registers all actual services with this runtime. The current desktop entry point still uses the older compositor factory composition path.

## 4. Desktop composition and Shell

### 4.1 Compositor crate

**Path:** `Aurea-Platform/aurea-compositor`.

Only a minimal manifest, README and empty library root remain. It has no service, desktop, DRM, rendering or protocol implementation modules and no dependencies.

**Status:** architectural placeholder only; no running compositor.

### 4.2 Desktop composition root — critical stale references

**Path:** `components/aurea-desktop`.

The current `Cargo.toml` declares:
- `aurea-compositor` with feature `drm`;
- feature `heif` forwarded to `aurea-compositor/heif`;
- `aurea-input-linux`, Shell and shared APIs.

But the current compositor manifest declares no features or dependencies. The source still contains:
- `src/compositor_factory.rs` importing `aurea_compositor::service::WaylandCompositorFactory`;
- `src/main.rs` importing `aurea_compositor::desktop::{WallpaperAsset, WallpaperFitMode}`;
- factory methods forwarding keyboard layout, workspace, wallpaper and trash state to the removed compositor API.

These modules do not exist in the current compositor crate. This is a confirmed source/manifest mismatch from static inspection and a direct reconstruction blocker. No compilation was run.

The desktop composition root also does not yet visibly register the platform services through `AuroraRuntime`; instead, it constructs the former compositor factory and passes it into Shell.

### 4.3 Shared Desktop API

**Path:** `Aurea-APIs/aurea-desktop-api`.
**Scale:** 222 Rust source files in the tree; one large public contract crate.

The crate exposes contracts for accessibility, appearance, applications, Clipboard, desktop/Dock, display, input, IPC, keyboard, language, menus, notifications, power, security, text, tiling, windows and other domains.

**Assessment:** broad API coverage exists, organized into domain modules. However, its root still defines `CompositorService`, `CompositorFactory` and `CompositorCreateInfo`, including a large bundle of Shell-owned channels/controllers. These are currently coupled to the deleted compositor composition model.

**Required next work:** audit public APIs by domain. Move compositor runtime/factory contracts out of the generic shared API if they are implementation/composition details; retain only stable cross-service semantic contracts. Do not split the API crate mechanically without identifying consumers.

### 4.4 Shell

**Path:** `Aurea-Shell/aurea-shell`.
**Scale:** 146 Rust source files.

The Shell has substantial source for Dock, Launcher, Quick Settings, panels, workspace interactions, settings registry, notification bus, application catalog, clipboard integration, input method, text insertion, system status and power/network/Bluetooth integration.

Its application lifecycle still accepts a `CompositorFactory`, starts a dedicated compositor worker thread and transfers compositor-specific capabilities. It therefore depends on the old composition model even though the compositor implementation has been deleted.

**Assessment:** substantial UI/policy source remains, but the Shell is not currently connected to a replacement Wayland/compositor runtime. Individual modules must be inventoried for which data is model/policy versus rendering/presentation.

## 5. Clipboard

### 5.1 Shared Clipboard service

**Path:** `Aurea-APIs/aurea-clipboard`.
**Scale:** 46 Rust source files.

Source includes a provider core, offers, transfers, per-client permissions, history, storage adapters and an authenticated Unix-socket IPC server/runtime. The IPC protocol has its own magic, version, operations and bounded frames. The server authenticates Unix peer credentials and enforces a private runtime directory and socket permissions.

**Architectural concern:** this is a private AureaOS Unix-socket transport for application Clipboard operations. The project requirement is that application Clipboard interoperability use the standard Wayland data-device protocol and that applications share one Clipboard owner. The current repository also has a separate standard Wayland client adapter. The intended relationship between these two paths is not unambiguously established by the current Shell wiring and must be decided before further Clipboard work.

**Scope conflict:** this crate contains a substantial Clipboard history implementation. The previously agreed initial Clipboard scope excluded history. Decide explicitly whether that product decision has changed; do not silently treat history as part of the accepted first implementation.

### 5.2 Standard Wayland Clipboard client adapter

**Path:** `Aurea-APIs/aurea-wayland-clipboard`.
**Source:** client, protocol and transfer modules.
**Manifest:** `wayland-client`, shared desktop API.

Its README documents the standard `wl_data_device` protocol, event-loop ownership, seat attachment, transfer limits and cancellation. The adapter does not own a private service or history store. Aurea Terminal Wayland is a source-integrated consumer.

**Assessment:** this aligns with the standard protocol requirement for application-side access. Shell's current manifest, however, depends on `aurea-clipboard` directly, not this client adapter. The application-wide consumption path must be unified and documented.

## 6. Notifications, Power and system services

- **Notifications:** `aurea-notifications` contains a domain core for IDs, records, manager, expiry, history, rate limits, scoped notifiers, sources and sinks. `aurea-notification-client` speaks the standard `org.freedesktop.Notifications` interface over the session bus. The client/core transport and Shell presentation path still need end-to-end ownership mapping.
- **Power:** `aurea-power-manager` depends on the shared desktop API and D-Bus. Shell attaches the power service. Exact authorization and backend lifecycle need inventory.
- **System status:** `aurea-system-status` exposes providers/snapshots and D-Bus integration. Shell consumes it for Dock/system presentation.
- **Storage:** `aurea-storage` defines backend-neutral contracts; `aurea-storage-local` provides local filesystem implementation.
- **Security:** `aurea-security` contains crypto, RPM and OSTree-related dependencies and local persistence integration. Its native dependency/build behavior should be inventoried separately; it is not part of compositor reconstruction.
- **Color:** `aurea-color` uses Little CMS bindings for ICC/color management.
- **Capture:** `aurea-capture` is a contract/core crate with no manifest dependencies; the actual frame-acquisition producer path remains to be mapped.
- **Text and fonts:** separate text and font service crates exist; Shell consumes text services. End-to-end font resolution and UI renderer consumption are not established by this inventory.
- **Appearance:** `aurea-appearance-client` reads the XDG Settings portal via D-Bus. Confirm whether this is a client compatibility adapter or the authoritative settings path.
- **Push:** `aurea-push` contains UnifiedPush distribution logic; it is not a core compositor dependency.

## 7. Media and Human Interfaces

- **Human Interfaces:** shared UI primitives and accessible control contracts; depends on the shared desktop API. Inventory the actual widgets, theme tokens, Fluent symbol handling, localization and renderer adapters separately.
- **Media:** image decoding and worker queues; optional HEIF support. Its build script compiles `src/jpeg/turbojpeg_shim.c` using the Rust `cc` build crate and links TurboJPEG. The inspected source is C, not C++; this is nevertheless a native-code exception to record and review, not evidence of C++ in the repository.
- **Panel Raster:** technology-independent raster builders for toasts, OSD, notification center and Quick Settings.
- **Panel Preview:** developer tool that renders panels to PNG using shared raster code.
- **Intelligence Host:** empty-dependency trusted host boundary; actual provider/runtime integration is not established by this inventory.

## 8. Aurea Terminal

Seven crates separate:
- PTY/session primitives (`aurea-terminal-core`);
- VT parsing (`aurea-terminal-vt`);
- terminal grid/screen/scrollback (`aurea-terminal-screen`);
- command completion (`aurea-terminal-completion`);
- session runtime/preferences/shortcuts (`aurea-terminal-runtime`);
- application controller (`aurea-terminal-app`);
- Wayland presentation/client integration (`aurea-terminal-wayland`).

The Wayland presentation crate uses standard `wayland-client` and protocols, xkbcommon/xkeysym, font shaping/rasterization and the shared Clipboard client adapter. This is a useful modular separation. Its renderer and host lifecycle still need to be reconciled with the future shared desktop rendering and Wayland service architecture.

## 9. Concrete blockers and decisions

| Priority | Finding | Why it matters | Required decision |
|---|---|---|---|
| P0 | Desktop factory and main still import deleted compositor modules and types. | Current composition root references source that no longer exists. | Retire/rewrite the old factory path only after agreeing the new service composition contract. |
| P0 | Desktop manifest requests compositor `drm` and `heif` features that the empty compositor does not define. | Manifest no longer matches the crate. | Route HEIF to the media crate; remove obsolete compositor feature forwarding when editing the desktop composition root. |
| P0 | Wayland crate currently only validates socket names; no display/client/protocol runtime is implemented in the inspected source. | There is no native Wayland server foundation to connect Shell/Windowing/Input. | Define and implement the required standard protocol/resource modules. |
| P0 | `aurea-session` source references Calloop but its manifest omits Calloop. | Direct source/manifest inconsistency; likely compilation blocker. | Choose service-vs-adapter ownership for event-loop integration and align manifest/source. |
| P1 | Shared Desktop API still exports compositor factory/service and a large compositor create-info bundle. | Generic API is coupled to the deleted runtime composition model. | Keep only stable semantic contracts in the API; move runtime wiring to composition layer. |
| P1 | Clipboard has both private Unix IPC service and standard Wayland client adapter. | Two access paths risk divergent ownership and contradict the agreed standard-protocol direction if both are application paths. | Choose one authoritative Clipboard owner and standard client access; define whether private IPC remains only for trusted service internals or is removed. |
| P1 | Clipboard history is implemented despite the earlier initial-scope exclusion. | Product scope drift and extra persistence/privacy behavior. | Explicitly defer or approve history; no silent inclusion. |
| P1 | KMS combines domain transaction state with Linux DRM/GBM execution modules. | Potentially broad ownership boundary and hard-to-reason resource lifecycle. | Map concrete consumers and resource ownership before deciding whether an adapter split is justified. |
| P1 | Shell and Desktop still depend on old compositor factory handoff. | Existing Shell modules are not connected to the native service architecture. | Define service composition/readiness/shutdown contract before reconnecting UI. |
| P2 | 222-file Desktop API and 146-file Shell are broad packages. | Risk of broad domain ownership and tangled cross-module dependencies. | Audit module/API ownership and dependency direction; split only where a real bounded domain exists. |
| P2 | Media compiles a C TurboJPEG shim. | Native code and build toolchain exception needs explicit review. | Confirm C shim necessity and keep it isolated; it is not C++. |
| P2 | No root Cargo.lock. | Exact resolved dependency graph and reproducibility are unavailable. | Regenerate only in the authorized verification phase after manifest reconciliation. |

## 10. Dependency and ownership map

Target dependency direction:

```text
Fedora kernel / drivers / Mesa / system infrastructure
                 |
       narrow Linux adapters
   (Session, Input Linux, DRM/KMS)
                 |
       AureaOS platform services
 (Input, Session, Wayland, DRM, KMS)
                 |
      domain and desktop services
 (Windowing, Clipboard, Notifications,
  Power, Storage, Color, Capture, Text)
                 |
      compositor / renderer coordinator
                 |
       Shell + Wayland applications
                 |
         Human Interfaces / UI
```

This is the target direction, not a claim that the current source is wired this way. In particular, the compositor/renderer coordinator is currently absent, Wayland server behavior is not yet implemented in the inspected crate, and the current Desktop entry point still uses the deleted factory API.

## 11. Recommended execution order

1. **Reconcile source/manifest mismatches:** Desktop factory references/features and Session Calloop declaration. Do not build yet.
2. **Agree service ownership contracts:** Wayland protocol resources, Input event flow, Session device lifecycle, KMS resource ownership, Windowing policy and Shell presentation.
3. **Implement the minimal Wayland server foundation:** display/client lifecycle and required standard protocol globals, then surfaces/buffers/seat roles in separate modules.
4. **Connect Input and Windowing through explicit protocol adapters:** keep policy in their existing domain crates.
5. **Define renderer-neutral scene and buffer-lifetime contracts; then a renderer service.**
6. **Reconstruct a thin compositor coordinator over the services.**
7. **Reconcile Shell startup, readiness, shutdown, Dock/Launcher/OSD/notifications and application clients.**
8. **Resolve Clipboard ownership and history scope before more feature work.**
9. Only after architecture reconstruction is accepted, request authorization for dependency resolution, builds, tests, CI, ISO and hardware verification.

## 12. Verification policy

This inventory used Git tree and source/manifest inspection only. No Cargo dependency resolution, formatting, build, test, CI, ISO creation, boot, GPU, input or hardware validation was performed. Findings labelled "likely compilation blocker" are static inconsistencies, not build output.

The inventory is a starting point for the architecture review. Update it when source ownership changes; do not mark a service integrated or verified based only on the presence of files or unit tests.
