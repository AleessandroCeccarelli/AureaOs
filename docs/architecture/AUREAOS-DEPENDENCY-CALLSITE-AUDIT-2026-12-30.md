<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Dependency Call-Site Audit — 30 December 2026

## 1. Scope and evidence

This is the first source-level pass following the workspace manifest census in [AUREAOS-DEPENDENCY-AUDIT-2026-12-30.md](./AUREAOS-DEPENDENCY-AUDIT-2026-12-30.md).

Repository: `AleessandroCeccarelli/AureaOs`, branch `main`.
This pass inspected the current source for the Session, KMS/DRM discovery, and Linux Input integration boundaries, together with the corresponding package manifests.

This document records what is visible in source. It does not claim successful compilation, native linking, runtime loading, hardware behavior, or test validation. No build, test, CI, ISO, or hardware operation was performed.

## 2. Session dependencies

### 2.1 `libseat = 0.2.4` — active production dependency, replacement remains justified

Manifest: `Aurea-Platform/aurea-session/Cargo.toml`.

Direct call sites:
- `src/session/backend/libseat.rs` imports `libseat::{Device, Seat, SeatEvent}`.
- `Seat::open` installs the callback and translates only `Enable` to AureaOS `Activate` and `Disable` to `Pause`.
- `Seat::name`, `get_fd`, `dispatch(0)`, `disable()`, `open_device`, `close_device`, and `switch_session` are used.
- Backend device handles are wrapped in private `LibseatDevice`; the public Session API does not expose libseat types.
- `src/session.rs` owns the AureaOS state, registration table, pending transitions and close-failure tracking.

Finding:
- The adapter boundary is real and useful: libseat types do not leak through the public Session API.
- The current backend still delegates seat control and device lifecycle to libseat.
- The visible callback translation exposes only Activate/Pause. It does not provide AureaOS with the complete explicit logind pause/force/gone, completion and replacement-FD lifecycle previously identified as required.
- The current `acknowledge_disable` delegates to `Seat::disable`; source inspection alone does not prove that the backend can delay the logind PauseDeviceComplete handshake until every consumer has quiesced.

Decision: **REPLACE, but not yet**. Implement a complete AureaOS-owned logind Session backend behind the existing public Session authority. Do not introduce a second concurrent logind controller. Keep this crate until the replacement contract and migration plan are complete.

### 2.2 `rustix = 1.1`, feature `fs` — active and narrowly justified

Manifest: `Aurea-Platform/aurea-session/Cargo.toml`.

Call sites in `src/session/device_access.rs`:
- `fcntl_getfl` / `fcntl_setfl` validate and establish `O_NONBLOCK`.
- `fcntl_getfd` / `fcntl_setfd` validate and establish `FD_CLOEXEC`.
- The implementation verifies the resulting flags after setting them.
- `AsFd` is used for descriptor borrowing and duplication through the standard library FD API.

Finding: this is direct syscall/descriptor policy, not session authority. The `fs` feature is used for the required fcntl operations. Do not replace it merely to reduce crate count; compare actual overlap with `nix` in the later cross-workspace pass.

Decision: **KEEP**.

### 2.3 `calloop = 0.14.5` — active integration dependency

Manifest: `Aurea-Platform/aurea-session/Cargo.toml`.

Call site: `src/session/backend/libseat.rs` creates a `calloop::generic::Generic<OwnedFd>` source with READ interest and level-triggered mode from a duplicated backend event FD. `AureaSession` exposes this source to its owner.

Finding: Calloop is used as event-loop integration for the session FD. The source does not establish Session policy. The manifest also pins Calloop in other core crates, so removal is a workspace-level event-runtime decision, not a local Session cleanup.

Decision: **REVIEW / KEEP for now**. Audit every workspace call site and lifecycle contract before considering an AureaOS-owned event-runtime abstraction.

## 3. KMS and DRM dependencies

### 3.1 `drm = 0.14.1` — active production use in KMS resource discovery

Manifest: `Aurea-Platform/aurea-kms/Cargo.toml`.

Call sites:
- `src/device/descriptor.rs` implements `drm::Device` and `drm::control::Device` for `LinuxDrmDevice<F>`.
- `src/resources/discovery.rs` imports `drm::control::{self, Device, Mode, ModeFlags}` and uses the wrapper to query DRM resources and mode metadata.
- `LinuxDrmDevice` accepts only a descriptor supplied by Aurea Session, checks its kernel DRM identity, and does not open a device node itself.

Finding: the crate is not merely present in the manifest; it is the typed DRM control/query layer. AureaOS already owns identity, resource snapshots, KMS state, atomic request validation, generations and retirement policy. The wrapper currently supplies UAPI access and query operations.

Decision: **ISOLATE / REVIEW**. Preserve the Session-derived descriptor boundary. A private UAPI adapter is only justified if a concrete wrapper limitation or security/maintenance issue is demonstrated. Do not replace the wrapper wholesale based on preference alone.

### 3.2 `drm-sys = 0.8.1` — active low-level UAPI use

Manifest: `Aurea-Platform/aurea-kms/Cargo.toml`.

Call site: `src/atomic/linux_uapi.rs` imports `DRM_IOCTL_BASE`, atomic/page-flip flags and `drm_mode_atomic`. It builds the kernel UAPI structure and submits it using Rustix ioctl. The AureaOS submission token is passed as `user_data` for exact page-flip correlation.

Finding: this is a direct low-level UAPI dependency with a specific purpose. It is not evidence that DRM policy is delegated to the crate. The source documents the ABI layout and pointer lifetime assumptions adjacent to the unsafe ioctl boundary.

Decision: **KEEP for UAPI coverage**, with version compatibility maintained alongside the selected `drm` wrapper.

### 3.3 `rustix = 1.1.7`, feature `fs` — active KMS syscall boundary

Manifest: `Aurea-Platform/aurea-kms/Cargo.toml`.

Call site: `src/atomic/linux_uapi.rs` uses `rustix::ioctl::{Updater, ioctl, opcode}` to issue the DRM atomic ioctl over a borrowed descriptor.

Finding: Rustix is used for the ioctl transport while `drm-sys` supplies the C-layout UAPI type and constants. This is a deliberate split in the current source.

Decision: **KEEP** pending the later `rustix` / `nix` / `libc` overlap review.

### 3.4 `gbm = 0.18.0` — active buffer allocation mechanism

Manifest: `Aurea-Platform/aurea-kms/Cargo.toml`.

Call site: `src/memory/gbm.rs` owns a map of `gbm::Device<OwnedFd>` keyed by AureaOS DRM identity. It duplicates a Session-derived DRM descriptor, initializes GBM from that duplicate, and exposes controlled buffer allocation using format, usage and modifier inputs.

Finding: GBM is not opening or acquiring a separate device authority in this implementation. It is the buffer allocation mechanism beneath AureaOS-owned KMS policy and resource lifetime rules.

Decision: **KEEP — platform mechanism**. Do not build a private GBM replacement. Continue auditing synchronization, buffer ownership and native linkage separately.

## 4. DRM discovery and hotplug

### 4.1 `udev = 0.9` — active production use

Manifest: `Aurea-Platform/aurea-drm-linux/Cargo.toml`.

Call sites:
- `src/monitor.rs` creates a `udev::MonitorBuilder`, filters the DRM subsystem, listens for events and maps Add/Change/Remove/Bind/Unbind into AureaOS event values.
- Events are filtered by card-node naming and seat membership; metadata includes sequence number, device identity, sysname, devnode and seat.
- The monitor exposes its borrowed FD for registration with the existing owner-thread event loop.
- `src/discovery.rs` uses udev device/sysfs metadata for card discovery and properties such as boot VGA.
- `src/manager.rs` selects a deterministic primary candidate from the discovered inventory.

Finding: udev supplies Linux device discovery and event metadata. AureaOS owns seat filtering, inventory, primary-card selection and the lifecycle decisions triggered by events. The monitor explicitly does not open devices or mutate Session/Display/KMS ownership.

Decision: **KEEP — platform mechanism**, behind the existing AureaOS discovery adapter.

## 5. Linux Input dependencies

### 5.1 `input = 0.9.1`, features `udev`, `libinput_1_19` — active production use

Manifest: `Aurea-Platform/aurea-input-linux/Cargo.toml`.

Call sites:
- `src/backend.rs` owns an `input::Libinput` context, dispatches it from an AureaOS Calloop EventSource and converts received native events through the AureaOS ingress path.
- `src/session.rs` / `src/session_access.rs` provide the libinput session-open/close callbacks through Aurea Session. Input does not independently open privileged device nodes.
- The adapter requires read-write and nonblocking flags, translates them to typed Aurea Session access, retains registration tokens, and accounts for close callbacks and deferred closes.
- `src/keyboard/xkb/layout.rs` is a separate XKB integration path; it does not make libinput a keyboard-layout database.

Finding: libinput is the hardware event processing engine, while AureaOS owns session authority, normalized event envelopes, ingress, device registry, keyboard services, policies and lifecycle. The two requested Cargo features are explicit and should be retained only after the later native ABI/package audit confirms the supported Fedora baseline.

Decision: **KEEP / ISOLATE**. Do not replace libinput with a home-grown hardware stack. Continue to ensure its native device-open callbacks always route through the single Aurea Session authority.

### 5.2 `libc = 0.2` — active boundary glue in Input

Manifest: `Aurea-Platform/aurea-input-linux/Cargo.toml`.

Call sites in `src/session_access.rs`:
- Uses `O_ACCMODE`, `O_RDWR`, `O_NONBLOCK`, and errno constants `EBUSY`, `EIO`, `EINVAL`.
- These values translate libinput's C callback contract into AureaOS Session policy and errno results.

Finding: this is narrow C ABI/errno glue at the libinput callback boundary. The source does not justify removing libc while the callback API remains C-shaped.

Decision: **KEEP** at this boundary. Revisit only if the binding/API changes.

### 5.3 `quick-xml`, `serde`, `sha2`, `tracing` — manifest-listed; detailed call-site pass pending

These are direct dependencies of `aurea-input-linux`, but this first source slice did not inspect all their call sites or feature behavior. No removal or replacement conclusion is made here. They remain in the broader audit queue.

## 6. Findings and next audit order

1. **Session/libseat is the only dependency in this inspected group with a source-backed architectural replacement case.** Its private adapter is already established, but the complete logind lifecycle is not yet implemented.
2. **KMS dependencies are currently mechanisms beneath AureaOS-owned policy.** DRM UAPI and GBM should not be rewritten without a demonstrated gap.
3. **udev and libinput are hardware/platform engines, not AureaOS product architecture.** Their use is bounded by AureaOS adapters and the shared Session authority.
4. **Calloop remains a cross-domain foundational review item.** It cannot be evaluated correctly from one crate.
5. The next source-level batch should cover the remaining Calloop users and then the font/rendering, terminal, IPC and serialization dependencies. Native linkage and RPM closure remain separate follow-up work.

## 7. Validation status

- Source and manifest inspection: completed for the dependencies explicitly described above.
- Full workspace call-site coverage: **not complete**.
- Native library/linkage verification: **not performed**.
- License/security/transitive dependency review: **not performed**.
- Build, tests, CI, ISO and hardware validation: **not performed**.
