<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS System Control Plane

**Status:** Architectural contract and future integration direction. This document does not claim that a unified control broker, all domain services, or Aurea Intelligence system-control integration are implemented.

## Purpose

AureaOS must expose its user-facing system capabilities through stable, typed and permission-controlled contracts. The same capability must have one authoritative owner and one public control surface, regardless of whether the request originates from System Settings, Quick Settings, the Shell, a first-party application, an accessibility tool or a future Aurea Intelligence action.

Aurea Intelligence (Aurea AI) is a future authorized client of these contracts. It must not become a second settings manager, hardware manager, media daemon or privileged control plane. It must not manipulate compositor internals, write configuration files behind service owners, invoke arbitrary shell commands or talk directly to hardware backends.

**The system owns capabilities; Aurea AI requests them.**

## Architectural shape

Keep four responsibilities separate:

1. **Domain service:** owns the real state and behavior of one system domain, such as appearance, audio, display, power or network.
2. **Public Aurea API:** exposes technology-neutral request, result, state and event contracts to authorized clients.
3. **Permission and policy broker:** authenticates the caller, checks capability grants and scope, applies policy, and requires confirmation where appropriate.
4. **Client/orchestrator:** presents controls or proposes actions. Aurea AI belongs here; it does not own the domain service or backend.

The API crate remains technology-independent. D-Bus or another IPC transport may expose these contracts across processes, but transport details and Fedora backend types must not leak into public domain types. In-process controllers are useful implementation details, not a substitute for a documented cross-process security boundary.

Do not create a monolithic SystemManager that owns every device and setting. Keep one manager/service per domain and a small shared capability catalogue/policy layer. A coordinator may route requests, but must not duplicate domain state.

## Capability domains

Visual awareness is a first-class context capability, not a generic permission bundled into desktop control. Its multi-monitor and privacy contract is defined in [AureaOS Visual Awareness and AI Privacy Boundary](AUREA-VISUAL-AWARENESS-AND-PRIVACY.md). It is deliberately separate from actions: permission to understand an authorized desktop view does not grant permission to change settings, operate applications or capture microphone/camera media.

The following is the intended extensible catalogue. It describes future public capability families, not a claim that every operation is already implemented.

| Domain | Example operations | Authoritative owner |
|---|---|---|
| Appearance | Read effective theme; request System/Light/Dark; read accessibility appearance preferences | Appearance/settings service |
| Audio | Read output/input devices and levels; set output volume; mute/unmute; select an available route; read microphone state | Audio session service using PipeWire/WirePlumber |
| Audio sessions | Inspect authorized playback sessions; control play/pause/stop/seek where the owning application/session supports it | Media-session service and owning player |
| Display | Read outputs, modes, scale and brightness capability; request supported brightness or display-policy changes | Display service; compositor owns KMS/output execution |
| Power | Request shutdown, restart or suspend through the existing confirmation and logind policy | Aurea Power Manager |
| Network | Read connectivity; request supported connection changes | Network service/NetworkManager adapter |
| Bluetooth | Read adapter/device state; request pairing or connection through an explicit user flow | Bluetooth service |
| Media | Query installed playback/encoding capabilities; request authorized playback, capture or processing sessions | Aurea Media service and session owner |
| Video capture | Request a camera or selected-screen capture session through the relevant portal/permission boundary | Capture service/portal and compositor adapter |
| Visual awareness | Explicitly enabled, visibly indicated, multi-monitor visual context with protected-source exclusion | Visual Awareness service, Aurea Capture and trusted compositor/portal boundary |
| Input | Read and change supported pointer, touchpad and keyboard preferences | Input/settings service |
| Notifications | Read permitted notification state; manage Do Not Disturb and notification preferences | Notification service |
| Accessibility | Read and change supported accessibility preferences; invoke authorized assistive actions | Accessibility service |
| Desktop | Request supported workspace, window-navigation and shell actions | Shell/window-management service |

The catalogue must be extensible: new AureaOS controls should be exposed by adding a typed domain contract and registering its capability, not by giving Aurea AI a new privileged shortcut.

## Audio and video are separate capability families

Audio and video must be considered from the beginning, even though Aurea AI will not be connected to them in the current implementation phase.

### Audio control

Audio control includes read-only state and bounded control requests: current output/input devices, volume, mute state, available routes, and supported per-session controls. PipeWire/WirePlumber remain the system audio routing foundation. The API must not expose raw PipeWire object handles or permit arbitrary graph mutation.

Changing the system output volume or mute state is a system setting action. Starting microphone capture is a different and more sensitive capability; it requires a user-visible active session, explicit permission, recording indicator, stop/revoke behavior and operation-time revalidation. Permission to adjust speaker volume must never imply microphone access.

### Video and camera

Video playback controls are mediated through the owning media session and only expose actions supported by that session. Video capture, camera access and screen capture are separate capabilities. A request to control playback must not grant camera or screen capture. Capture must reuse Aurea Capture and the approved portal/compositor path; no AI-specific capture path is permitted.

The compositor remains the GLES2/EGL renderer and output authority. It does not become an AI media processor. Decode, encode, audio routing and synchronization remain in media/session services outside the compositor frame path.

## Request model

Public operations should use typed requests and typed results. Avoid arbitrary key/value setting writes and command strings.

A control request should carry, as appropriate:

- stable capability and operation identifiers;
- API version;
- typed target identifier (for example an output or audio session), never an unchecked device path;
- validated requested value;
- caller identity derived from the trusted transport, not supplied by the caller;
- request identifier, deadline and cancellation;
- permission/grant context resolved by the broker;
- result state and a typed failure reason.

Clients should be able to read a capability snapshot, subscribe to state changes and submit a request. The owning service validates the request against current hardware and policy, applies it, then publishes the resulting state. A successful request means the owner accepted/applied the operation; it must not be reported as successful merely because a message was queued.

Use stable semantic identifiers and preserve compatibility across service/backend changes. Unsupported operations and unavailable hardware must be reported honestly. The API must not promise a control that the current device or driver cannot perform.

## Permission and safety model

Visual awareness is separately authorized from system control. It may cover all displays selected by the user, but Wallet, passwords, administrator credentials, passkeys, private keys, payment cards and credential-broker data are an absolute exclusion zone. This exclusion cannot be granted or overridden. See the [Visual Awareness privacy boundary](AUREA-VISUAL-AWARENESS-AND-PRIVACY.md).

Use least privilege and separate read, adjust, control, capture and destructive scopes. Example capability identifiers may include:

- `system.appearance.read`, `system.appearance.change`
- `system.audio.read`, `system.audio.volume`, `system.audio.route`
- `system.audio.capture`
- `system.media-session.read`, `system.media-session.control`
- `system.display.read`, `system.display.configure`, `system.display.brightness`
- `system.video.capture`, `system.camera.capture`, `system.screen.capture`
- `system.power.request`
- `system.network.read`, `system.network.configure`

These names are illustrative stable-contract candidates; they are not currently registered grants.

Policy requirements:

- Read-only queries may be granted separately from mutations.
- A user may grant a narrow capability to Aurea AI without granting it to every provider module or every application.
- Provider modules never receive ambient hardware or system-service access.
- Every operation rechecks authorization at execution time; revocation cancels active protected work where applicable.
- Ordinary reversible controls such as changing theme or volume may follow a user-configured consent policy and must remain visible/auditable.
- Sensitive operations such as microphone/camera/screen capture require explicit session activation, visible indicators and immediate stop/revocation.
- Destructive or consequential actions (power transitions, disconnecting critical network paths, changing security settings) require a confirmation preview and explicit approval.
- Unknown operations, unsupported targets and missing permissions fail closed.
- AI output is untrusted input. It can propose a typed operation, never authorize itself or execute arbitrary commands.

Aurea AI must show what it intends to change, the target and the expected effect. The user must be able to cancel. The service owner remains responsible for validating the final request.

## Appearance example

Aurea AI asking to enable Dark mode must submit a typed appearance request to the Appearance/Settings owner. That owner persists the user's preference, resolves the effective theme and publishes the normal appearance snapshot. Shell, applications and Human Interfaces consume the same published state. Aurea AI does not recolor windows itself or send private theme messages to individual applications.

The same pattern applies to volume and brightness: route a request to the domain owner, let that owner validate hardware support and apply the change, then publish the authoritative resulting state.

## Relationship to Aurea Intelligence

Aurea Intelligence owns provider orchestration, context disclosure, AI request lifecycle and the mapping from a natural-language request to a typed action proposal. It does not own system settings, audio/video pipelines, capture devices or compositor state.

The future `actions` layer should use a provider-neutral action catalogue derived from the registered AureaOS capabilities. It must:

1. resolve the user's intent to a known typed operation;
2. check that the target and requested value are valid;
3. request the appropriate user grant and any operation-specific confirmation;
4. present a human-readable preview;
5. submit the operation through the public Aurea API;
6. report the authoritative result from the owning service.

If a capability is not implemented, not available on the hardware, not granted or not supported by the active provider/session, Aurea AI must say so and offer no fake success.

Provider modules must not be able to register arbitrary privileged actions. The system capability catalogue and service policy define what can be invoked; provider adapters only return model output.

## Implementation boundaries and sequencing

Do not connect Aurea AI to every system control now. Preserve the architecture in small steps:

1. Keep existing domain APIs and service owners authoritative; document capability identifiers and read/write boundaries.
2. Introduce a shared capability descriptor and typed action proposal/result vocabulary in `aurea-desktop-api`, without binding it to AI or a provider.
3. Add broker-side caller identity, grant evaluation, operation-time authorization and revocation semantics.
4. Expose domain contracts incrementally, starting with low-risk read-only snapshots and reversible appearance controls.
5. Add audio volume/mute and display brightness only through their owning services and only where the hardware/backend supports them.
6. Add media-session controls, audio capture, camera and screen capture as separate scoped capabilities, reusing existing PipeWire, Aurea Media and Aurea Capture boundaries.
7. Connect Aurea Intelligence's typed actions only after the relevant domain contracts, permission UI, confirmation UX and audit behavior are complete.

No provider SDK, AI runtime or model dependency belongs in the domain API crate. No AI integration is required for boot, login, desktop interaction or ordinary settings use.

## Non-goals

- No direct hardware control from Aurea Intelligence or provider modules.
- No arbitrary shell/terminal command execution as a system-control API.
- No single global manager that owns all domain state.
- No implicit microphone, camera, screen or ambient media access.
- No AI-specific audio/video capture or playback stack.
- No promise that a hardware control exists when the driver/backend does not expose it.
- No current Aurea AI integration implied by this architecture document.


## Privileged AI interface isolation

The privileged IPC and capability-broker boundary is specified in [AureaOS AI Privileged Interface Security](AUREA-AI-PRIVILEGED-INTERFACE-SECURITY.md). Aurea Intelligence is an OS-attested client, not a string or identity supplied by the caller. Only the dedicated Aurea Intelligence Host service may connect to the AI capability broker. Provider adapters, ordinary applications, scripts and remote agents are untrusted and must never receive the privileged endpoint, descriptors, keys or direct domain-service access.

The broker must authenticate the kernel-reported peer identity and SELinux domain, bind requests to the active user/session, evaluate narrow per-operation grants and revalidate authorization immediately before dispatch. Domain services must reject direct AI/provider requests outside this broker path. A static secret embedded in a binary is not an identity mechanism. If OS isolation or mandatory access control is unavailable, the privileged AI endpoint remains disabled. These are implementation requirements, not claims that the protections are already active.
