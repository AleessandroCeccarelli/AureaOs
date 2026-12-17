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

Clipboard is owned by AureaOS. Every application, including every first-party native application, is only a source or destination of data; no application may own a private system-wide Clipboard provider or transfer clipboard payloads directly to another application.

The canonical user-visible flow is:

`App A — Copy text/image → AureaOS Clipboard Service → App B — Paste text/image`

For ordinary application-to-application copy/paste, every native Wayland application and every Flatpak Wayland application uses the standard `wl_data_device` protocol. The Compositor maps the source and destination Wayland clients to session-scoped Clipboard identities and routes offers and reads through the one authoritative `ClipboardService`. An ordinary Wayland app does not need to link `aurea-clipboard`, know a private socket path, register with an AureaOS-only catalog or use a clipboard portal. This standard path is the universal interoperability boundary for supported Wayland apps.

First-party AureaOS applications must use the shared Human Interfaces text controls and the platform's Clipboard path; they must not implement their own selection service or bypass the Compositor/provider. The typed `ApplicationClipboard` contract and `ApplicationContext::clipboard()` are available for AureaOS-specific operations and application-service integration. The authenticated Unix IPC adapter wraps the same central service; it is not another Clipboard owner and is not required for basic Wayland copy/paste. The current SDK helper `aurea_clipboard::ipc::session_application_context()` builds a context by resolving the fixed Clipboard socket beneath the OS-provided `XDG_RUNTIME_DIR`; application code does not choose or construct the socket path. Terminal is currently wired to this helper; a universal launcher that supplies typed contexts to every future first-party process is still a separate integration task.

Copy publishes one MIME-typed offer to AureaOS Clipboard. Text controls should offer UTF-8 text (for example `text/plain;charset=utf-8`); image controls should offer the actual supported image representation they can stream (for example `image/png`). Do not claim a MIME type that the application cannot produce. Clipboard owns the current offer identity, source/destination authorization, MIME negotiation, stream lifecycle, bounded transfer and cancellation. The source application remains responsible for its own selection and document. For Cut, delete the selected source content only after publishing the Clipboard offer succeeds.

Paste asks the same service for a compatible representation. The destination must not contact the source application directly or read an app-private cache. It must collect the returned stream away from the graphical event loop, enforce the API limits and insert the result into its own focused control. If no compatible MIME representation exists or authorization fails, Paste must fail visibly without bypassing the service. Replacing/clearing an offer or disconnecting its source invalidates stale reads.

Capabilities remain independent and least-privilege:
- `ClipboardWrite`: publish a selection.
- `ClipboardRead`: read the current selection.
- `ClipboardHistoryRead`: list and read retained history.
- `ClipboardHistoryClear`: clear retained history.

Declaring a capability does not grant it. Current-selection access does not imply history access. The service rechecks authorization for each protected operation and revocation cancels active transfers. The user-facing copy/paste workflow must continue to work when history is disabled or unavailable.

For typed AureaOS integration, use the standard context rather than constructing a transport client:
```rust
let context = aurea_clipboard::ipc::session_application_context()?;
let clipboard = context.clipboard();
```

The same `TextEditor::execute_async(MenuCommand)` dispatcher is used by the Edit menu, text context menu and keyboard shortcut adapter. For a focused native text control, pass key presses to `TextEditor::handle_key_shortcut_async(key, modifiers)` using `MenuShortcutModifiers`; only do so while that text control owns keyboard focus and after compositor-reserved global shortcuts have their normal priority. The compositor must not globally intercept text-editing shortcuts. Non-paste commands are applied immediately; Paste returns a cancellable `TextEditorCommandResult::PendingPaste`. The application retains that pending operation and calls `poll_paste(&mut pending)` from its UI loop until it returns `Applied`, `StaleTarget` or `Completed`, or an error. Dropping the pending operation cancels the transfer. The application must also call `editor.on_focus_lost()` as soon as the control loses keyboard focus, and `editor.on_detach()` before its view is detached or reused; do not rely only on a later poll to reject the result. This keeps collection off the UI thread and applies completed text only on the UI thread while the original editor still owns focus and its state has not changed.

Applications using another toolkit must adapt that toolkit's focused text control to the same system-owned Clipboard flow and shared `MenuCommand` semantics; they must not create a second Clipboard implementation.

To support history, implement `ClipboardWriteSource::history_snapshot` with a cheap immutable snapshot that remains readable after the live selection is replaced. Sources that cannot provide this lease are not captured. The single session Clipboard provider is composed by Shell and shared with ShellRuntime and the Compositor. Ordinary native and Flatpak Wayland copy/paste uses Smithay's standard `wl_data_device` selection path directly; the compositor observes native offers for optional history and first-party API access but does not proxy the ordinary receive operation through a second relay. Offers created through the first-party typed API are published back into Smithay's data-device selection and can be pasted by ordinary Wayland clients. The authenticated Unix IPC server and Shell permission-broker path are present in the production composition; the first-party Terminal is currently wired to the typed IPC adapter. The SDK helper `aurea_clipboard::ipc::session_application_context()` is an optional typed entry point and is not required for ordinary Wayland copy/paste. A universal launcher for injecting this typed context into every future first-party process remains outstanding. The persistent content-history backend remains gated; history is disabled by default and the live selection path is independent of it. See [Clipboard and History Architecture](../architecture/AUREAOS-CLIPBOARD-AND-HISTORY.md) and [Desktop Interoperability Contract](../architecture/DESKTOP-INTEROPERABILITY-CONTRACT.md).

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

This guide describes the intended integration contract, not a finished developer platform. Internal authenticated Unix IPC and the Shell runtime permission broker are now present for the first-party Clipboard path. The installer-consumed manifest format, universal application launcher/capability injection, external SDK distribution and third-party application certification process remain incomplete.

See [AureaOS Application API Architecture](../architecture/AUREAOS-APPLICATION-API-ARCHITECTURE.md) for the authoritative platform boundary and implementation status.
