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

Clipboard integration is a platform-wide application contract: every application, regardless of UI toolkit or purpose, uses the same session-injected `ApplicationContext::clipboard()` capability and the shared `aurea_desktop_api::clipboard::ApplicationClipboard` contract. The trusted launcher supplies the capability from the authenticated session; applications must not discover socket paths, create private Clipboard clients, or implement parallel transports. Native AureaOS text controls should use the shared Human Interfaces text editor and shared Edit/context-menu commands. Declare only the required capabilities: `ClipboardWrite`, `ClipboardRead`, `ClipboardHistoryRead` and, only when offering a clear-history action, `ClipboardHistoryClear`. Current-selection access does not imply history access. Clipboard offers default to `Sensitive`. Use `ClipboardWriteOffer::new_classified(..., General)` only for content your app has determined is safe to retain; password, credential, payment and one-time offers must remain `Sensitive` or `Ephemeral`. For a native shared text editor, the application obtains the injected handle and creates the standard control:

```rust
use aurea_human_interfaces::controls::text::TextEditor;

let mut editor = TextEditor::from_application(&application_context)
    .expect("Clipboard capability was not supplied to this application");
```

The same `TextEditor::execute_async(MenuCommand)` dispatcher is used by the Edit menu, text context menu and keyboard shortcut adapter. For a focused native text control, pass key presses to `TextEditor::handle_key_shortcut_async(key, modifiers)` using `MenuShortcutModifiers`; the Desktop API resolves the physical event against the canonical shortcut table. This keeps shortcut identity shared with the menu contract and avoids each application maintaining a separate Ctrl-key map. Only send events to this adapter while the text control owns keyboard focus, and only after the application has given compositor-reserved global shortcuts their normal priority. The compositor must not globally intercept text-editing shortcuts. Non-paste commands are applied immediately; Paste returns a cancellable `TextEditorCommandResult::PendingPaste`. The application retains that pending operation and calls `poll_paste(&mut pending)` from its UI loop until it returns `Applied`, `StaleTarget` or `Completed`, or an error. Dropping the pending operation cancels the transfer. The application must also call `editor.on_focus_lost()` as soon as the control loses keyboard focus, and `editor.on_detach()` before its view is detached or reused; do not rely only on a later poll to reject the result. This keeps collection off the UI thread and applies completed text only on the UI thread while the original editor still owns focus and its state has not changed.

Applications using another toolkit must adapt that toolkit's focused text control to the same `ApplicationClipboard` capability and shared `MenuCommand` semantics; they must not create a second Clipboard implementation.

To support history, implement `ClipboardWriteSource::history_snapshot` with a cheap immutable snapshot that remains readable after the live selection is replaced. Sources that cannot provide this lease are not captured. The public API contracts, authenticated Unix application IPC, Shell-owned permission broker composition, bounded history capture engine and generic Aurea Storage archive adapter are implemented. The production Shell starts the authenticated IPC listener, and the first-party Terminal currently receives its session socket endpoint from the Shell launcher. The shared SDK entry point is `aurea_clipboard::ipc::session_application_context()`: it consumes only the session endpoint injected by the trusted launcher and returns the standard `ApplicationContext`; it does not trust a caller-supplied application identity. This launcher injection is not yet a universal app-launcher facility: every additional out-of-process AureaOS application must be wired through the same trusted launcher contract before it can claim Clipboard integration. The persistent content backend remains gated; the current session configures history disabled by default and uses an explicitly volatile store. See [Clipboard and History Architecture](../architecture/AUREAOS-CLIPBOARD-AND-HISTORY.md).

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
