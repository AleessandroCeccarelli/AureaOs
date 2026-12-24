# AureaOS native repository reconstruction

Status: active migration plan  
Baseline archive: `archive/legacy-smithay-2026-12-22`  
Operational branch: `main`

## Objective

Make `main` the canonical AureaOS implementation. Smithay is not a target runtime dependency and must not remain as a hidden compatibility layer. Fedora/Linux infrastructure and public standards remain valid foundations: Linux kernel, evdev/libinput, udev, libseat, DRM/KMS, GBM, EGL, Mesa, Wayland protocol specifications and direct Wayland protocol libraries.

The archive branch is a read-only recovery reference. All implementation work, commits and integration happen on `main`.

## Reconstruction rules

1. Preserve the current complete repository snapshot in the archive branch before destructive restructuring.
2. Keep reusable AureaOS code: APIs, shell, terminal, clipboard, notifications, settings, localization, design assets, packaging, documentation and platform services.
3. Keep AureaOS domain contracts and policy native; adapters must remain narrow and must not reproduce an external framework's internal architecture.
4. For each migrated subsystem, move the actual production call path to the AureaOS implementation before deleting the old path.
5. A subsystem is considered migrated only when its production path, state ownership, lifecycle, error handling and protocol boundary no longer depend on Smithay.
6. No parallel legacy/native dispatchers are allowed to become permanent. During a transition, the native path must replace the old path as a single owner, not merely observe or log events.
7. Do not remove a subsystem's behavior while replacing its implementation. Preserve user-visible functionality and API contracts.
8. No X11 or Xwayland.
9. Keep the Rust workspace coherent after each structural step. Do not leave orphan source files, duplicate module trees or unused compatibility code.
10. No build, test or clippy runs unless explicitly requested; record static checks separately from runtime verification.

## Repository baseline

The archived tree contains 2,210 tracked files. Fifty paths contain the word `smithay`; this is only a filename inventory, not the full dependency surface. Smithay imports and types are also embedded in many files whose names do not mention it.

The workspace already contains reusable independent crates, including `aurea-desktop-api`, `aurea-input`, `aurea-input-linux`, shell, terminal, clipboard, notifications, text services, font services and human-interface components. They must be assessed by dependency and call-path, not moved blindly.

## Migration order

### 0. Archive and inventory
- Keep the complete baseline on the archive branch.
- Inventory workspace crates, Smithay imports, Smithay feature activation, protocol delegates, render paths, input paths, DRM/KMS paths, session paths and tests.
- Classify each component as reusable, extractable AureaOS logic, or Smithay implementation.

### 1. Linux session and input
- Make `aurea-input-linux` the only production libinput ingress.
- Route lifecycle and normalized samples through the AureaOS event contract.
- Move keyboard, pointer, touch, gesture, tablet and tablet-pad policy into AureaOS-owned dispatch.
- Remove the Smithay libinput backend and old dispatcher only after all event classes have a native production consumer.

### 2. Wayland server and protocol ownership
- Own the Wayland display, client lifecycle, globals, resources and protocol state directly.
- Implement required protocol interfaces using Wayland protocol crates and specifications.
- Move XDG shell, popup, surface, seat, selection, data-device, text-input and output protocol handling out of Smithay.
- Preserve client interoperability and protocol semantics.

### 3. Rendering and composition
- Own surface trees, damage, frame callbacks, buffers, shm/dmabuf handling, subsurface and popup composition.
- Use EGL/GLES, GBM, Mesa and DRM/KMS directly.
- Replace Smithay renderer abstractions and GLES backend with AureaOS-owned resource and presentation lifecycle.

### 4. DRM/KMS and outputs
- Own device discovery, modesets, page flips, synchronization, hotplug, multi-GPU and output lifecycle.
- Keep kernel DRM interfaces and userspace libraries as infrastructure, not Smithay wrappers.

### 5. Final dependency removal
- Remove Smithay from Cargo manifests, feature graphs, imports, generated lockfile entries, documentation and CI.
- Remove obsolete source files and Smithay-only tests.
- Confirm the workspace and packaged ISO no longer include Smithay.

## Completion gate for every subsystem

A migration step is complete only when:
- there is one AureaOS-owned production implementation;
- all production call sites use it;
- lifecycle, error and teardown paths are covered;
- no direct or transitive Smithay type crosses its boundary;
- no stale duplicate implementation remains;
- relevant tests and hardware verification are planned or explicitly deferred.

## Current known blockers

- `aurea-compositor` still declares Smithay as a Git dependency.
- Its `drm` feature activates Smithay DRM, GBM, libinput, udev and libseat backends; `gles` activates Smithay EGL/GLES renderer features.
- `server/input.rs` registers the AureaOS-owned `aurea_input_linux::LinuxInputBackend` as the active Calloop libinput source. The old `server/input/dispatch.rs` path is absent from the current tree; `server/input/native_dispatch.rs` consumes the native event envelopes.
- The native dispatcher already applies AureaOS policy for selected event families (including keyboard transitions, relative pointer motion/buttons, touchpad gestures, touchscreen contacts and tablet-tool/pad state), but other normalized families still reach an explicit "awaiting AureaOS policy dispatch" path. This is not a complete Input migration.
- Smithay types still cross Input/compositor boundaries (for example touch slots, pointer/axis state and tablet descriptors), and the compositor manifest still activates Smithay features. These are remaining extraction tasks, not evidence that the old Smithay input event source is active.
- Wayland display/client/protocol state, rendering, surface composition, popup/window management, DRM presentation and output lifecycle still contain Smithay-backed production paths.

## Working policy

All new commits go to `main`. The archive branch is never used for development or merged wholesale. Reusable code is brought into the native architecture in coherent subsystem-sized changes; Smithay-dependent behavior is reimplemented against Linux and Wayland interfaces, then its old implementation is removed.
