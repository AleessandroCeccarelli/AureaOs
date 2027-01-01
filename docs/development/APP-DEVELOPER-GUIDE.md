<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Developing Applications for AureaOS

- Status: initial developer contract; not yet a released SDK.
- Target: AureaOS Roma 1.0, Fedora Linux 45, Wayland-only.
- API crate: `aurea-desktop-api`.

## 1. The central rule

AureaOS applications share the platform's services and design language. First-party and third-party applications must use documented AureaOS APIs for platform-owned experiences instead of implementing parallel system behavior.

This includes notifications, appearance and accessibility preferences, window/workspace integration, file access, credentials, device permissions, search and system installation/update workflows as those APIs become available.

Applications remain free to choose a suitable implementation language or UI toolkit. Using a different toolkit does not exempt an application from the platform's security, accessibility, interaction and service contracts.

## 2. Developer requirements

- Give the application a stable reverse-DNS-style identifier.
- Declare the AureaOS API version targeted by the application.
- Request only the capabilities actually needed.
- Treat capability declarations as requests, never as grants.
- Treat `RequiresUserConsent` as pending user action, not approval.
- Never cache a local grant record as authorization; the system broker must authorize each protected operation.
- Use AureaOS Human Interfaces semantic tokens and accessible interaction patterns.
- Submit notifications through the system notification service.
- Use mediated credential/passkey flows; never store or export private keys.
- Use file and device portals for user-controlled access.
- Respect system appearance, reduced-motion, contrast and accessibility preferences.
- Handle service unavailability, denial, cancellation and revocation as normal outcomes.
- Avoid depending on compositor internals, private shell modules or undocumented IPC names.

## 3. Initial Rust contract

The current workspace crate exposes the initial application contract under:

```rust
use aurea_desktop_api::application::{
    ApiVersion, ApplicationCapability, ApplicationId, ApplicationManifest,
    CURRENT_API_VERSION,
};
```

The manifest type records application identity, name, version, target API version, optional summary and requested capabilities. Call `validate()` before accepting a manifest.

This API foundation is currently Rust-only. No external SDK package, stable binary interface, D-Bus client library, installer integration or running permission broker has been released. The crate now defines typed permission request/decision/grant contracts, but these types do not grant access by themselves. D-Bus is the selected desktop IPC transport; its service interfaces are being specified. The public surface may evolve before the first stable SDK release.

## 4. Capability principles

Capabilities are explicit and least-privilege. Examples include notifications, reading appearance, requesting window/workspace integration, file access, network client access, audio playback/capture, camera, screen capture, mediated credential operations and bounded security scanning through Aurea Shield.

Applications that request a file inspection through the system service must declare `ApplicationCapability::SecurityScan`. This capability is deliberately narrow: it does not grant arbitrary file access, permission to execute a file, quarantine/remediation authority, direct ClamAV access or access to the threat database. The application must still provide a user-authorized/readable file object through the approved platform path; Aurea Shield validates the descriptor and applies its own scan policy.

A manifest declaration does not grant access. Runtime authorization must bind the request to the authenticated installed application and be enforced by the service receiving the request. The broker must re-check the current SecurityScan grant for every operation; a client-supplied trigger such as `FirstExecution` is not proof that an execution attempt actually occurred.

Sensitive permissions must be granted through AureaOS-owned UI and remain inspectable and revocable in system settings.

The target system-wide Wayland selection is owned by the AureaOS compositor's native `wl_data_device` implementation. The compositor crate is currently a reconstruction boundary and does not yet provide the complete runtime. Every application will be a source or destination; no application owns a private system-wide Clipboard provider.

For ordinary Copy/Paste, native Wayland and Flatpak Wayland applications use the standard `wl_data_device` protocol directly. The source publishes MIME types it can actually provide; the destination requests a compatible representation. Once the native compositor path is complete, the AureaOS compositor will own the current selection and route the transfer. Applications do not link an AureaOS Clipboard library, connect to a private Clipboard socket, request a Clipboard portal, or use an AureaOS-specific permission broker for basic Copy/Paste.

The Terminal follows this same rule: its host delegates the standard data-device objects to the reusable `aurea-wayland-clipboard` adapter. It has no private Clipboard transport or IPC bootstrap. First-party applications must use the shared adapter from their Wayland host (or an equivalent standard Wayland implementation); shared Human Interfaces controls may provide consistent Edit commands and shortcuts but must not introduce another transport or selection owner.

Drag-and-drop uses the same standard `wl_data_device` global through the compositor-owned drag manager. Application hosts can use `aurea-wayland-drag-drop` beside the Clipboard adapter: both stay on the host's Wayland event loop, while payload providers stream requested MIME representations on workers. Use `aurea-desktop-api::drag_drop::FileUriList` and `FileUriListReader` for local file references as `text/uri-list`. Start a drag only with the serial from the real pointer press and its originating surface. The destination owns file-level decisions such as validating paths, asking before overwrite, and applying a move after the transfer succeeds; the compositor routes data and never edits application documents.

Use real MIME representations (for example `text/plain;charset=utf-8` or `image/png`) and do not advertise formats that cannot be produced. Keep transfers bounded and asynchronous; handle source cancellation, client disconnection and selection replacement without blocking the graphical event loop. Cut deletes the source selection only after publishing succeeds. Paste inserts data into the destination application's focused control; the Compositor never edits application documents or simulates keystrokes.

Clipboard History, durable history storage, app-specific clipboard capabilities, private IPC, custom transfer registries and Clipboard-specific consent prompts are not part of the core system Clipboard contract. They are excluded from the current implementation scope and must not be reintroduced as dependencies of ordinary copy/paste. XWayland interoperability must use the standard X11/Wayland compatibility path.

The shared Edit menu, text context menu and keyboard shortcut adapter must dispatch to the focused text control. Copy, Cut and Paste must ultimately use the platform's standard Wayland data-device integration; the Human Interfaces layer must not introduce an ApplicationClipboard capability, private IPC, or a parallel selection registry.

Text controls may keep their own selection, focus and undo/redo state. A platform adapter is responsible for publishing and receiving Wayland data asynchronously. Copy/Cut publication must complete with an explicit success or failure result; a request merely being queued is not success. Cut may delete the source selection only after successful publication and only if the original editor state remains current. Paste may be applied only to the original focused control while its target remains valid. Losing focus, changing the buffer, detaching or dropping the control must cancel or invalidate pending operations.

The technology-independent asynchronous host boundary (`TextClipboardBackend::request_text_publish` and `request_text_paste`) is part of `aurea-desktop-api`, so Human Interfaces remains independent of any client toolkit and Wayland implementation details. The reusable Rust adapter is provided by `aurea-wayland-clipboard`: it keeps its data-device protocol objects (plain `wayland-client`) on the application event-loop thread and gives controls a thread-safe request handle. Each application host must still bind the standard `wl_data_device_manager`, delegate the data-device objects with `delegate_aurea_clipboard!`, dispatch queued operations and supply a genuine input serial. A publication result confirms that the source was installed and the request flushed; Wayland does not provide a separate compositor ownership acknowledgement. The Terminal host is the first integrated consumer: its host module is now a thin callback/request bridge and the MIME transfer, worker limits, source lifecycle and serial consumption live in the shared adapter. Other application hosts must integrate the same adapter or an equivalent standard Wayland implementation.

Clipboard History is an optional future feature and is not part of this application contract. Do not implement history capture hooks, persistence, history UI, or a second clipboard manager as part of ordinary Copy/Paste.
## 5. Design and interaction

Applications should look and behave as members of one desktop:

- use AureaOS Human Interfaces tokens rather than hard-coded competing palettes;
- respond to system appearance and accessibility preferences;
- provide keyboard navigation, focus indication and accessible names;
- use system notifications and standard window/workspace behavior;
- preserve familiar file, drag-and-drop and clipboard workflows through approved platform contracts;
- avoid unnecessary custom title bars, notification surfaces or system status indicators.

Applications need not share identical layouts. They must share consistent system integration and predictable behavior.

## 6. Compatibility

The application API uses major/minor versioning. A major change may break compatibility; a minor release adds backwards-compatible contracts. Applications must not assume that a newer minor API exists on an older platform.

AureaOS will publish a stable external compatibility promise only after the IPC transport, authorization model, service contracts and SDK packaging have been implemented and reviewed.

## 7. Aurea Intelligence integration

The third-party AI integration is documented in [Aurea Intelligence — Third-Party Developer API and Permission Model](../architecture/AUREA-INTELLIGENCE-THIRD-PARTY-DEVELOPER-API.md) and the approved [ChatGPT Integration and Capability Bus](../architecture/AUREAOS-ROMA-CHATGPT-INTEGRATION-AND-CAPABILITY-BUS.md). The current Rust contracts provide bounded Aurea Intelligence inference requests, explicit text, selected-document and system-selected media input variants, typed request events and provider/data-flow disclosure metadata, application AI declarations, action and context-provider descriptors/proposals, and client/action/context-provider traits. AureaOS Roma uses OpenAI/ChatGPT as its sole provider; provider connection and switching are Host-owned and are not selectable by applications. Apps declaring AI tasks must declare `ApplicationCapability::AiInference`; publishing app actions or context providers requires `AiActionProvider`; remote processing is separately declared through `AiRemoteProcessing`. These are contracts only: no stable external SDK, D-Bus transport, consent UI or running host is available yet. A selected-document reference is never trusted by itself; the system service must validate it against a user-authorized selection.

## 8. Current limitations

This guide describes the intended integration contract, not a finished developer platform. The previous first-party Clipboard IPC and typed capability path is being retired; ordinary Copy/Paste uses the standard Wayland protocol. The installer-consumed manifest format, universal application launcher/capability injection, external SDK distribution and third-party application certification process remain incomplete.

See [AureaOS Application API Architecture](../architecture/AUREAOS-APPLICATION-API-ARCHITECTURE.md) for the authoritative platform boundary and implementation status.
