<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AURORA Session Pause — Participant Inventory and First Reconstruction Scope

**Status:** source-backed architecture inventory for native Session, Display and Input composition. Desktop now registers the Session owner/source; Display and Input consumers are not yet composed. No build, test, CI, ISO or hardware validation was performed or authorized.

## 1. Purpose

The Disable contract requires the composition/session coordinator to know
which active components own resources opened through Aurea Session. This
inventory distinguishes:

- components that exist in the repository;
- components currently instantiated by the production desktop entry point;
- components that must participate once the native compositor is reconstructed;
- components that do not automatically depend on libseat.

A crate existing in the workspace is not evidence that it is active in the
desktop process.

## 2. Current source-backed inventory

| Component | Current source state | Current production composition | Pause classification |
|---|---|---|---|
| Aurea Session | Owns one libseat Seat and its device registrations; exposes open/close and dispatch | Desktop worker now opens one `AureaSession` and registers its Calloop readiness source on the existing compositor loop | Session coordinator/authority, not its own consumer participant |
| Linux Input | `LinuxInputBackend` owns a libinput context and Calloop event source; `AureaSessionInputAccess` routes device opens/closes through an existing `Rc<RefCell<AureaSession>>` | Desktop entry point does not construct the backend or the session adapter | Mandatory participant when composed and opening seat-managed input devices |
| Native Display / DRM-KMS | `aurea-display`, `aurea-kms` and `aurea-drm` contain lifecycle, topology, event decoding, session-backed descriptor and read-only discovery foundations | Desktop has no Linux DRM card discovery/admission adapter and no live Display/KMS owner or readiness source | Mandatory participant when the native display owner opens seat-managed DRM devices |
| Device Lighting | Neutral service contract and Linux provider boundary are documented; no production provider composition is established | No active provider is composed in the reviewed desktop path | Conditional participant only for a provider that owns a libseat-managed device node |
| Sysfs LED / platform attributes | Linux provider boundary explicitly treats sysfs attributes separately from libseat device nodes | No provider is currently composed | Not a libseat participant solely because it accesses sysfs; it still needs its own permission and pause policy |
| Shell | Owns presentation, interactions and its UI session state | Existing Shell path is present, but it is not the platform seat owner | Not a libseat participant unless a future implementation directly owns a seat-managed device, which is not the intended boundary |
| AURORA Runtime | Generic service lifecycle with `start()` and `stop()` | No production runtime composition was found in the reviewed desktop entry point | Not a libseat participant and must not own the seat |

## 3. First reconstruction participant set

The first native compositor/Input composition must register participants by
actual resource ownership, not by crate name.

### Required when instantiated

1. **Native Display / DRM-KMS owner**
   - Participates when it owns a DRM device opened through Aurea Session.
   - Stops modesetting, page-flip and device I/O; invalidates device-dependent
     state; releases duplicated descriptors and the corresponding session
     registration before acknowledging pause.
   - It does not exist as an active implementation in the current
     compositor boundary. This is a future required participant, not a
     currently registered one.

2. **Linux Input context**
   - Participates when `LinuxInputBackend` is constructed with
     `AureaSessionInputAccess` and libinput has opened session-managed devices.
   - Stops event dispatch and new device admission, destroys or quiesces the
     libinput context so its close callbacks run, and confirms that all
     session registrations have been closed.
   - The backend and adapter exist, but are not currently composed by the
     reviewed desktop entry point.

The coordinator must not register a placeholder participant for a component
that has not been constructed. During incremental startup, the participant
set is the exact set of live consumers that own session-managed resources.

### Conditional

3. **Device Lighting HID provider**
   - Participates only when a concrete provider opens a HIDRAW or other
     device node through Aurea Session.
   - A provider using only sysfs is not a libseat participant.
   - A future provider may own both kinds of resources; only its
     session-managed handles belong to this participant contract.

No generic hardware manager or global participant registry is implied.
Participant registration remains local to the composition/session
coordinator.

## 4. Pause and resume obligations

Every registered participant must expose a bounded, explicit outcome:

- **Quiesced:** no new session-bound I/O can begin; in-flight I/O is stopped
  or completed according to the participant's bounded policy; duplicated
  descriptors and session registrations are released.
- **Failed:** the participant cannot prove quiescence. It must identify
  itself and retain no false availability claim.

A successful pause requires every currently registered required participant
to report Quiesced. The coordinator then acknowledges Disable promptly,
according to the libseat contract. If a participant fails, the coordinator
must follow a separately approved fail-safe policy; it must not report a
successful graceful pause.

On Enable, participants reacquire resources through the session owner and
validate them independently. A participant reports ready only after its
resources and device state have been revalidated. Old descriptors and
endpoint generations are not reused.

The participant callback must not run while the coordinator holds the
mutable `RefCell<AureaSession>` borrow used for libseat dispatch. This is
required because Input close callbacks borrow the same session to close
registrations.

## 5. Composition ordering

The intended first reconstruction order is:

1. Establish one Aurea Session owner and its owner-thread dispatch boundary.
2. Establish the native Display/DRM-KMS resource owner and its release path.
3. Compose Linux Input against that same session instance and define its
   context teardown/recreation path.
4. Register only the live session-bound consumers with the coordinator.
5. Define Device Lighting provider participation only when a concrete
   session-managed provider is selected.
6. Connect Shell as a client of public service contracts; do not make Shell
   the owner of the seat or hardware descriptors.

This is an architecture order, not permission to implement all components
in one change. Complete and review each boundary before moving to the next.

## 6. Decisions still open

This inventory does not decide:

- the exact owner-thread coordinator API or participant trait;
- the maximum quiescence budget and timeout policy;
- the fail-safe action when a participant cannot quiesce before libseat's
  acknowledgement deadline;
- whether a participant is stopped/recreated or retains a context across
  pause, where safe;
- the precise startup and rollback integration with AURORA Runtime.

These decisions must be made before changing Aurea Session, Input or Runtime.
Do not add speculative APIs, a generic pause/resume surface to
`ServiceLifecycle`, or a global event bus.

## 7. Source references

- `Aurea-Platform/aurea-session/src/session.rs`
- `Aurea-Platform/aurea-input-linux/src/backend.rs`
- `Aurea-Platform/aurea-input-linux/src/session_access.rs`
- `Aurea-Platform/aurea-input-linux/src/session.rs`
- `components/aurea-desktop/src/main.rs`
- [Session Disable — Quiescence and Acknowledgement](18-SESSION-DISABLE-QUIESCENCE-ACKNOWLEDGEMENT.md)
- [Desktop Composition — Session Ownership](17-DESKTOP-COMPOSITION-SESSION-OWNERSHIP.md)
- [Device Lighting Linux Provider Boundary](13-DEVICE-LIGHTING-LINUX-PROVIDER-BOUNDARY.md)

## 8. Related device access contract

The ownership of the libseat registration, consumer descriptor duplicate and domain-specific teardown is specified in [Aurea Session — Domain Device Access and Resource Ownership](26-SESSION-DOMAIN-DEVICE-ACCESS-OWNERSHIP.md). This inventory identifies which consumers participate; document 26 defines how each consumer owns and releases its device resources.

## 9. Validation boundary

This document records source inspection only. No code was changed, no
participant was registered, and no build, test, CI, ISO or hardware
validation was performed or authorized.


## 10. Desktop Session source and next participant boundary — 27 December 2026

The current Desktop composition now constructs one AureaSession on the
compositor worker and registers its readiness source with the existing
Wayland/Calloop runtime. The Session owner is active composition infrastructure,
not a pause participant.

The live participant inventory remains empty because Desktop currently
constructs neither Display nor Input and opens no SessionDevice. The Pause
handler's immediate acknowledgement is therefore valid only for this exact
empty state.

The next participant boundary is Display/DRM-KMS, before Input. Source review
shows that:
- `aurea-display` owns output identity, topology, per-device lifecycle and
  KMS generation authority, but does not open device nodes;
- `aurea-display::discover_display_device` accepts an already-open
  `LinuxDrmDevice` and performs read-only resource/EDID/sysfs/routing scans;
- `aurea-kms::LinuxDrmDevice` wraps a descriptor already acquired through
  Aurea Session and does not open a node;
- `aurea-kms::create_event_source` duplicates the session-owned DRM
  descriptor for Calloop readiness;
- no Desktop-owned Linux DRM card discovery/admission adapter or live
  Display/KMS source owner is currently composed.

The next slice must establish that adapter and its candidate handoff without
moving privileged open authority out of Aurea Session. It must not add Input
as a participant until Display's complete source removal, scanout retirement,
descriptor release and partial-failure path has been connected.

Source inspection only; no build, test, CI, ISO or hardware validation.
