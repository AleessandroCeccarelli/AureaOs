<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS External Dependency Audit — 30 December 2026

## 1. Purpose and audit boundary

This document establishes a repository-backed baseline for deciding which external dependencies AureaOS must keep, isolate, replace or remove. Its purpose is to prevent repeated, ad-hoc dependency decisions and to distinguish ownership of AureaOS behavior from use of maintained platform mechanisms.

Repository inspected: `AleessandroCeccarelli/AureaOs`, default branch `main`, source revision at the time of this audit: `19cc77d495820da12f08975da57a0bfcf4657878`.

The audit inspected:
- the root workspace manifest and all 42 package manifests;
- the committed root `Cargo.lock`;
- the existing dependency register and Fedora technology policy;
- the Fedora Live image package manifest at `tools/iso/fedora/config.xml`.

This is a **manifest and architecture audit**, not a claim that every dependency was compiled, linked, loaded or exercised on hardware. The Cargo lockfile contains 378 package records and 349 distinct package names at this revision. These counts include AureaOS workspace packages and transitive packages; they are not counts of direct third-party dependencies.

## 2. Governing decision

AureaOS must own its product architecture, public contracts, policies, resource ownership, lifecycle, recovery and user experience. It does not need to reimplement every maintained Linux mechanism, protocol, codec, cryptographic primitive or standards implementation to achieve that ownership.

A third-party dependency is unacceptable when it:
- becomes the owner of an AureaOS domain's state or lifecycle without an explicit decision;
- forces compositor, session, input, display or shell architecture;
- leaks external framework types into technology-neutral AureaOS contracts;
- creates overlapping authorities for the same device or system resource;
- cannot be isolated, audited, updated or replaced at a defined boundary.

A dependency is not automatically unacceptable merely because it is external, written in C, or distributed by Fedora. The deciding factors are its role, trust boundary, maintenance, security, licensing, ABI and replacement cost.

## 3. Decision vocabulary

| Decision | Meaning |
|---|---|
| KEEP — platform mechanism | Use the maintained Linux/Fedora implementation behind an AureaOS-owned adapter. Do not fork or duplicate it without a demonstrated requirement. |
| KEEP — focused library | Retain a narrowly scoped implementation of a standard, algorithm or data format. Keep it behind AureaOS contracts where practical. |
| ISOLATE | Keep for now, but prevent its types and lifecycle from spreading beyond the owning adapter. |
| REPLACE | Remove after an AureaOS-owned implementation covers the complete required contract and has a validation plan. |
| REVIEW | Current evidence is insufficient to decide. Inspect call sites, features, transitive/native dependencies, licensing and actual behavior before changing it. |
| REMOVE | Delete only when no production, packaging, build or supported compatibility path requires it. |

No dependency is marked for removal solely because an equivalent could theoretically be written in Rust.

## 4. Direct Cargo dependency inventory

The following inventory groups the external dependencies declared directly in package manifests. Workspace-local `aurea-*` path dependencies are internal dependencies and are not listed as third-party libraries.

### 4.1 Session and Linux system interfaces

| Dependency | Current role / owner | Decision | Rationale and boundary |
|---|---|---|---|
| `libseat` (Rust crate `=0.2.4`, native libseat) | `aurea-session` | **REPLACE** | It currently mediates seat and device access. The logind pause/force/gone and replacement-FD semantics required by AureaOS are not exposed by the current libseat callback boundary. Replace it with one AureaOS-owned Session backend. Never run a parallel logind controller. |
| `rustix` | Session, KMS | **KEEP** | Rust-oriented access to Linux syscalls and file-descriptor operations. It is a mechanism, not a session or compositor architecture. |
| `libc` | Input, storage, terminal, Wayland clipboard, security, media/build paths | **KEEP / REVIEW USAGE** | Low-level ABI and system constants. Avoid duplicate wrappers where rustix or a focused crate already provides the required safe API; retain only where a required ABI is not covered. |
| `nix` | Clipboard, Security, local storage | **REVIEW / CONSOLIDATE** | Overlaps some rustix/libc functionality. Audit actual APIs and error/ownership semantics before deciding whether to consolidate. Do not mechanically replace working code. |
| `udev` | DRM Linux discovery and Input Linux | **KEEP** | Device discovery and hotplug are Linux platform responsibilities. AureaOS owns filtering, identity, policy, event ordering and lifecycle above this adapter. |
| `calloop` | Session, Input Linux, KMS, Wayland, Compositor, Desktop | **REVIEW — shared foundational dependency** | It supplies event-loop integration, not the policy of those domains. Replacing it would affect several core services. First audit source ownership, wakeups, fairness, teardown and FD registration. Consider an AureaOS event-runtime abstraction only if it provides real value; do not build a second event loop just to remove a crate. |
| `ctrlc` | Aurea Shell | **REVIEW** | Signal handling is narrow and may be handled by the process/runtime boundary. Check whether Shell needs this crate or whether the Desktop supervisor already owns shutdown signals. |

### 4.2 Graphics, display and input

| Dependency | Current role / owner | Decision | Rationale and boundary |
|---|---|---|---|
| `drm` | KMS | **ISOLATE / REVIEW** | Rust wrapper over DRM UAPI. Aurea KMS owns atomic transactions, resource generations, scanout and retirement. Audit wrapper coverage and unsafe/native behavior before considering a narrower in-house UAPI adapter. |
| `drm-sys` | KMS | **KEEP for UAPI coverage** | Low-level DRM definitions/bindings. It must not own policy or lifecycle. Keep version alignment with the selected DRM ABI wrapper documented. |
| `gbm` | KMS | **KEEP — platform mechanism** | Buffer allocation/import and integration with Mesa/DRM. Do not implement a private GBM replacement. AureaOS owns buffer ownership, synchronization and retirement rules. |
| `input` (Rust libinput binding) | Input Linux | **KEEP / ISOLATE** | Binding to the maintained libinput engine. Aurea Input owns device policy and normalized event contracts; libinput supplies mature hardware processing such as touchpad and tablet behavior. |
| `xkbcommon` | Terminal Wayland and platform input integration | **KEEP — standards/platform engine** | Keyboard layout, keymap and compose behavior. Do not create a private keyboard database or incompatible keymap engine. |
| `xkeysym` | Terminal Wayland | **KEEP** | XKB keysym constants and conversion support; small focused standards data. |
| `wayland-server` | Aurea Wayland | **KEEP — protocol implementation** | Implements the Wayland server-side protocol machinery. AureaOS owns compositor behavior, object policy and lifecycle. |
| `wayland-client` | Wayland clipboard and Terminal Wayland | **KEEP** | Client protocol machinery for AureaOS applications. Keep it at client adapter boundaries. |
| `wayland-protocols` | Wayland server and Terminal client | **KEEP — standards** | Protocol definitions, including staging/unstable features where explicitly selected. Review protocol maturity and compatibility per feature. |
| `memmap2` | Terminal Wayland | **KEEP / REVIEW** | Memory mapping for shared-memory transport. Verify FD ownership, bounds and mapping lifetime in the owning adapter. |

### 4.3 IPC, serialization and data formats

| Dependency | Current role / owner | Decision | Rationale and boundary |
|---|---|---|---|
| `zbus` | Appearance, Notifications client, Power Manager, Security, System Status, Shell | **KEEP — IPC mechanism** | D-Bus transport and proxy/signal support. AureaOS owns service contracts, authorization, policy and lifecycle. Avoid implementing D-Bus itself. Audit blocking calls and ensure they never stall compositor/event-loop threads. |
| `serde` | Desktop API, Input Linux, Security and transitive consumers | **KEEP** | Serialization framework; keep wire formats and compatibility rules explicitly owned by AureaOS. |
| `serde_json` | Push and Security | **KEEP / REVIEW** | JSON format support. Validate untrusted input, size limits and error paths at service boundaries. |
| `toml` | Human Interfaces | **KEEP** | Configuration format parser. AureaOS owns schema, defaults, validation and migration. |
| `quick-xml` | Input Linux | **KEEP / REVIEW** | XML parsing for imported data/configuration. Validate document size, entity handling and schema expectations. |
| `regex` | Terminal Screen | **KEEP** | Focused text matching implementation; not an architectural dependency. |
| `unicode-segmentation` | Desktop API and Terminal Screen | **KEEP** | Unicode grapheme boundaries. |
| `unicode-width` | Terminal Screen | **KEEP** | Unicode terminal-cell width. |
| `sha2` | Color, Security and Storage Local | **KEEP** | Standard hash implementation. Do not invent cryptographic algorithms. |
| `zeroize` | Desktop API, System Status, Shell, Security dev dependencies | **KEEP** | Reduces residual exposure of sensitive values in memory. |
| `tracing` | Input Linux | **KEEP / REVIEW** | Structured diagnostics. Keep sensitive data out of logs and define AureaOS logging policy independently. |

### 4.4 Security, update and cryptography

| Dependency | Current role / owner | Decision | Rationale and boundary |
|---|---|---|---|
| `chacha20poly1305` | Security | **KEEP** | Audited authenticated-encryption primitive. Do not replace with home-grown cryptography. |
| `getrandom` | Security | **KEEP** | Secure randomness sourced from the operating system. |
| `librpm` | Security | **KEEP — platform integration** | RPM metadata/package integration. AureaOS may own update policy and UI, not reimplement RPM parsing/signature semantics. |
| `ostree` | Security | **KEEP — platform integration** | OSTree deployment and repository mechanism. AureaOS owns update orchestration, policy and recovery contracts. |
| `rustls` (through ureq feature) | Push | **KEEP** | TLS implementation. Preserve certificate validation and secure defaults. |
| `ureq` | Push | **KEEP / ISOLATE** | HTTP client for the optional ntfy provider. Network transport should remain behind the Push provider contract. |

### 4.5 Fonts, rasterization, media and color

| Dependency | Current role / owner | Decision | Rationale and boundary |
|---|---|---|---|
| `fontdue` | Panel Preview | **KEEP / REVIEW** | Font rasterization for preview tooling. Confirm whether production rendering uses a separate stack and document the intended font pipeline. |
| `rustybuzz` | Panel Preview | **KEEP** | Text shaping. |
| `harfrust` | Terminal Wayland | **KEEP / REVIEW** | Rust shaping implementation. Compare behavior and font feature coverage with the shared AureaOS font pipeline to avoid unnecessary duplicate shaping stacks. |
| `skrifa` | Terminal Wayland | **KEEP** | Font metadata and outline access. |
| `swash` | Terminal Wayland | **KEEP / REVIEW** | Glyph rasterization. Audit overlap with fontdue and define one shared production font/rendering strategy where possible. |
| `resvg` | Terminal Wayland | **KEEP** | SVG rendering. Keep untrusted SVG resource limits and parsing policy in the adapter. |
| `image` | Media | **KEEP** | Image decoding for selected raster formats. Aurea Media owns format policy, resource limits and API. |
| `libheif-rs` | Media, optional `heif` feature | **KEEP — optional** | HEIF/HEIC support. Keep optional and ensure native codec dependencies are present only in supported image profiles. |
| `lcms2` | Color | **KEEP — color science** | ICC color transforms. Do not implement color-management mathematics from scratch. |
| `png` | Panel Preview | **KEEP** | PNG output for developer preview tooling. |
| `cc` | Media build dependency | **REVIEW** | Build helper used by native dependency compilation. Build-time only; verify why it is required and keep it out of runtime image requirements. |

### 4.6 Terminal and process support

| Dependency | Current role / owner | Decision | Rationale and boundary |
|---|---|---|---|
| `vte` | Terminal VT | **REVIEW / ISOLATE** | VT/ANSI parser. Aurea Terminal owns terminal semantics, state and behavior. Audit whether the crate only tokenizes sequences or also constrains parser behavior; replace only if required semantics cannot be controlled. |
| `ctrlc` | Shell | **REVIEW** | Process signal convenience layer; may overlap Desktop shutdown supervision. |
| `tracing` | Input Linux | **KEEP / REVIEW** | Diagnostics only; not a service lifecycle authority. |

## 5. Native Fedora/RPM dependency inventory

The image manifest explicitly includes native platform packages and development packages. These are distinct from Cargo crates and must be audited separately.

### 5.1 Core platform mechanisms to retain

| Fedora/native component | Current purpose | AureaOS ownership |
|---|---|---|
| Linux kernel, kernel modules, firmware | Hardware drivers and device support | AureaOS configures and integrates; it does not replace drivers. |
| systemd, systemd-udev, PAM, polkit | Boot, device events, login/session and authorization infrastructure | AureaOS defines its service integration and authorization policy. |
| D-Bus broker/daemon | System IPC transport | AureaOS owns service APIs and permissions. |
| libdrm, Mesa GBM, EGL, GLES/GLVND, DRI drivers | GPU and rendering mechanisms | AureaOS owns compositor/rendering policy and resource lifecycle. |
| libinput, libwacom, xkeyboard-config, libxkbcommon | Input and keyboard/tablet platform data | AureaOS owns normalized input behavior and user settings. |
| Wayland client/server libraries and protocol packages | Wayland interoperability | AureaOS owns its compositor and application behavior. |
| PipeWire, WirePlumber, GStreamer | Audio/media graph and multimedia infrastructure | AureaOS owns user-facing audio/media services and policy. |
| FreeType/fontconfig | Font discovery and native font infrastructure | AureaOS owns font selection, catalog, theme and presentation policy. |
| RPM, OSTree | Package and deployment infrastructure | AureaOS owns update experience, policy and recovery. |

### 5.2 Session packages requiring follow-up

The image manifest currently includes `libseat` and `libseat-devel`. The latter is listed for build and later removed in the uninstall section. Once the AureaOS Session backend no longer links to libseat, both package entries and any associated build requirements must be reviewed and removed if no other component requires them.

The presence of systemd/logind is not a reason to implement a second session authority. The future AureaOS backend must use one controller connection and own device acquisition, pause completion, resume FD replacement and teardown as one coherent lifecycle.

### 5.3 Build-only packages

Packages such as `cargo`, `rust`, `gcc`, `make`, `pkgconf-pkg-config`, `*-devel`, `clang`, `rpm-devel` and `ostree-devel` are build inputs in the image manifest. Their presence in the build environment must not be confused with runtime library requirements. The final image's uninstall rules must be reviewed alongside actual dynamic linkage before changing them.

## 6. High-priority architectural findings

### 6.1 Session: libseat is a replacement candidate

The current direct Rust dependency is declared in `Aurea-Platform/aurea-session/Cargo.toml` and the implementation has already been isolated under `src/session/backend/libseat.rs`.

The replacement must cover, at minimum:
- exclusive logind control and a single authority;
- exact device identity (major/minor) and per-device state;
- distinct graceful pause, forced pause and device-gone handling;
- synchronous `PauseDeviceComplete` after consumers have quiesced;
- resume with a newly supplied file descriptor;
- descriptor generations and safe invalidation of old duplicates;
- admission/re-admission through Session only;
- fail-closed error handling and shutdown/recovery semantics.

Do not remove libseat until these behaviors are implemented and the affected consumers have a defined migration. Do not add a parallel zbus controller beside the existing libseat authority.

### 6.2 Event loop: shared dependency, not an isolated cleanup

Calloop is shared by several core crates. Removing it would affect the compositor, Wayland, KMS, Session, Input and Desktop. The audit must first establish whether the current event-loop ownership and source registration model is actually limiting AureaOS. A future AureaOS event-runtime contract may isolate Calloop without requiring an immediate replacement.

### 6.3 Input: preserve mature hardware processing

The current `input` crate is the Rust libinput binding. It must not be mistaken for an external compositor framework. Replacing libinput would require AureaOS to own a broad set of hardware-specific behaviors, quirks and device support. The current preferred boundary is to keep libinput as a Linux mechanism and keep policy, normalized events, device identity and lifecycle in AureaOS.

### 6.4 Graphics: own lifecycle, not driver stacks

DRM/KMS, GBM, Mesa and kernel drivers are platform mechanisms. AureaOS must own atomic state policy, generations, scanout ownership, framebuffer retirement, hotplug orchestration, output topology and recovery. A private DRM UAPI adapter may be considered only after a concrete limitation in the current wrapper is demonstrated.

### 6.5 Duplicate low-level interfaces

The workspace uses `rustix`, `nix` and `libc`. This is not automatically wrong, but it creates overlapping capability surfaces. A separate usage audit should identify each syscall/API, why the chosen crate is needed, whether a safe equivalent already exists, and whether a consolidation would reduce unsafe code or improve clarity.

### 6.6 Font and rendering stack consistency

The repository has multiple font-related dependencies across Terminal Wayland and Panel Preview. The shared font services crate currently has no direct dependencies. Before introducing more font libraries, define one AureaOS font pipeline contract covering discovery, fallback, shaping, rasterization, color glyphs, caching and resource limits. Tooling-only preview dependencies should remain clearly separated from production dependencies.

## 7. Replacement prerequisites

A dependency may be replaced only when all relevant conditions below are satisfied:

1. **Capability specification:** the exact behavior used by AureaOS is documented, including edge cases and failure behavior.
2. **Ownership:** one AureaOS service owns state, descriptors, resource lifetime and recovery.
3. **Protocol/ABI contract:** external interfaces are documented and versioned; no private assumptions are spread across callers.
4. **Security review:** trust boundaries, input validation, privilege, resource exhaustion, race conditions and failure handling are addressed.
5. **Compatibility matrix:** supported Fedora baseline, hardware classes and relevant protocol versions are identified.
6. **Migration plan:** every production caller, build manifest, RPM requirement, image rule and document is accounted for.
7. **Validation plan:** static review, formatting, unit/integration tests, system tests and hardware evidence are defined at the appropriate stage.
8. **Removal proof:** after migration, no active source, build, runtime, packaging or documentation path still requires the dependency.

## 8. Required follow-up audits

The manifest-level census is the baseline, not the end of the work. The next audits should be completed in this order:

| Order | Audit | Why |
|---:|---|---|
| 1 | Direct dependency call-site and feature audit | Confirm each direct dependency is actually used, identify feature flags, unsafe/native boundaries and exact pin rationale. |
| 2 | Native linkage and RPM package audit | Map Cargo crates to Fedora shared libraries, build-only packages and runtime package requirements. |
| 3 | Transitive dependency and license inventory | Review the 349-package lockfile closure, licenses, maintenance, security advisories and duplicate versions. |
| 4 | Duplicate capability audit | Focus on rustix/nix/libc, calloop, font shaping/rasterization and image/media decoders. |
| 5 | Replacement feasibility records | For each REPLACE/REVIEW item, specify owned implementation scope, estimated complexity and acceptance criteria. |

No dependency is to be removed or replaced merely as part of this inventory. Each implementation change must remain within the active work block and must not reopen completed domains without a concrete reason.

## 9. Explicit non-goals

This audit does not propose:
- writing a private kernel, GPU, DRM, GBM, Mesa, libinput, Wayland or D-Bus implementation;
- replacing cryptographic algorithms with home-grown code;
- removing all C ABI usage regardless of safety or platform requirements;
- introducing C++ or language bridges;
- replacing every Rust crate with first-party code;
- changing Fedora's package baseline or removing Fedora system services;
- running builds, tests, CI, ISO creation or hardware validation as part of this documentation pass.

## 10. Audit status

- Manifest census: completed for the inspected repository revision.
- Direct dependency classification: initial architectural classification recorded.
- Cargo lockfile presence and package counts: confirmed.
- Fedora image package inventory: inspected.
- Direct call-site audit: pending.
- Native linkage/RPM closure: pending.
- Transitive license/security audit: pending.
- Runtime/build/hardware verification: not performed.

This register is intended to be maintained as a living architectural control. Any new third-party dependency must be recorded with its owner, purpose, decision, security/maintenance rationale and replacement condition before it becomes part of a core AureaOS domain.
