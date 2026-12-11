<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Intelligence — System AI Architecture

## Status

Approved product direction and implementation contract. This document defines integration boundaries; it does not claim that a provider, speech engine, OCR pipeline or graphical AI surface is implemented.

## Third-party application integration

Aurea Intelligence is intended to be available to authorized third-party applications through the public, provider-neutral AureaOS API. Applications may submit bounded, user-authorized inference requests and may optionally publish typed app-owned actions and context providers for system experiences. They never receive the trusted host identity, provider credentials or privileged system-control channel. The complete developer API, capability model, macOS/Windows research and EU privacy requirements are defined in [Aurea Intelligence — Third-Party Developer API and Permission Model](AUREA-INTELLIGENCE-THIRD-PARTY-DEVELOPER-API.md).

## Product direction

**Aurea Intelligence is not itself an AI model. It is the intended stable system integration point (host/runtime contract) into which AI provider modules may be installed.** Its planned job is to connect the operating system and its applications to whichever AI module the user configures, while keeping the same system APIs, permissions, context rules and user experience. This describes the target architecture, not an implemented host/runtime.

ChatGPT is the first planned provider module. Tomorrow it could be replaced or joined by other remote providers or local models. Adding, removing or changing a provider must not require rewriting the desktop, Quaero or application integrations: clients talk only to Aurea Intelligence's provider-neutral contracts. Provider-specific protocols and SDKs remain inside their respective modules.

Provider setup is per user and system-wide. The target experience is that the user connects/configures a provider once in Aurea Settings; the future Aurea Intelligence host stores the resulting protected provider credential/profile through a user-scoped Aurea credential service and makes the configured provider available to authorized clients. This flow depends on services that are not yet implemented. Quaero, the desktop assistant/chatbot and first-party applications do not each implement their own login or store provider secrets. They invoke the same orchestrator and inherit the same account status, quota/error reporting and user privacy controls. A user may configure more than one provider and select a default or a per-task provider without changing application code.

The shared setup experience must not falsely imply that every provider's consumer subscription grants API access. Authentication, subscription entitlement, API usage and billing are provider-specific and must be explained during connection. AureaOS unifies configuration and access; it cannot manufacture provider entitlements.

Aurea Intelligence also separates AI-provider connectivity from operating-system capabilities. A provider module does not receive arbitrary access to the machine. When an operation needs files, microphone, screen content, clipboard or a desktop action, it requests the corresponding typed capability through AureaOS APIs and the system permission broker. AureaOS supplies only the authorized interface and scope. If access is not granted, unavailable or unsupported, the operation must report that clearly; the provider cannot bypass the boundary. This makes access behavior consistent across providers instead of depending on what an individual AI agent happens to be able to access.

Aurea Intelligence is not a hard dependency for boot, login, input, search or basic desktop operation.

Quaero owns the unified global search and conversational experience, including local/offline search, online tools and the chatbot surface (see [Quaero Unified Search and AI](QUAERO-UNIFIED-SEARCH-AND-AI.md)). Aurea Intelligence owns provider selection, request lifecycle, context assembly, privacy policy, capability authorization and audit metadata. The compositor remains a renderer and input/window authority; it must never call a model or upload screen content itself.

## Text, voice and accessibility integration

The system-wide text, dictation, read-aloud and assistive-text architecture is defined in [Aurea Text and Accessibility Architecture](AUREA-TEXT-AND-ACCESSIBILITY.md). Aurea Intelligence consumes those capabilities through typed, permissioned interfaces; it does not own microphone capture, text focus, the accessibility tree or speech output devices.

## System capabilities

Aurea Intelligence may eventually control supported AureaOS settings and services through the shared [AureaOS System Control Plane](AUREA-SYSTEM-CONTROL-PLANE.md). This is a future client integration, not an active connection. The control plane covers domain-owned capabilities such as appearance (including Light/Dark theme), audio volume and routing, display brightness, power, network, input, notifications, media sessions and authorized capture. Each operation has its own typed contract and permission scope; AI never receives direct hardware or backend access. Audio playback control, microphone capture, video playback, camera capture and screen capture are distinct capabilities.

Expose independently permissioned capabilities:

| Capability | Experience | Activation |
|---|---|---|
| ai.conversation | Conversational assistance | Explicit user request |
| ai.dictation | Speech-to-text into the focused text field | User starts/stops dictation |
| ai.read-aloud | Read selected text or authorized content aloud | User selects content |
| ai.screen-context | Explain a visible window, dialog, chart or desktop state | User invokes Ask about this screen |
| ai.ocr | Extract text from a selected region or image | User selects source |
| ai.summarize | Summarize selected text, document or transcript | User selects source |
| ai.translate | Translate selected text or permitted document excerpt | User selects source and target |
| ai.rewrite | Rewrite, proofread or change tone of selected text | User selects text |
| ai.accessibility | Describe selected visual content and assist reading | User invokes an assistive action |
| ai.desktop-actions | Propose safe settings, navigation and application actions | User request and confirmation |

Capabilities are separate. Dictation does not imply ambient microphone access. Screen context does not imply continuous desktop capture. Read-aloud does not imply permission to inspect unrelated windows.

## Architecture and ownership

Keep implementation modular. Aurea Intelligence is intended to become the stable host and contract boundary; provider modules are replaceable integrations, not owners of system resources. The host, orchestrator and provider adapters remain implementation work. Proposed modules, initially within a small aurea-intelligence workspace component unless a concrete process boundary requires otherwise:

- provider: provider-neutral request, response, streaming, capability and error contracts.
- account: per-user provider profiles, protected credentials, connection status, default-provider selection and entitlement metadata, shared by every authorized AureaOS client.
- providers/chatgpt: ChatGPT API adapter, authentication integration and provider-specific protocol translation.
- providers/local: future local inference adapter; no local model is required for the first integration.
- orchestrator: provider selection, request lifecycle, retries, cancellation, timeouts and bounded concurrency.
- context: typed context sources and explicit context assembly; no ambient unrestricted desktop scrape.
- permissions: capability checks, consent, session grants, revocation and operation-time revalidation through the Aurea permission broker. This is the only route for provider modules to use protected OS capabilities; providers never receive ambient or unrestricted desktop access.
- privacy: data classification, redaction, disclosure summary, retention policy and local/remote routing.
- speech: microphone session, audio framing, speech recognition and text insertion adapters.
- screen: user-selected screen/window capture, OCR and structured visual context.
- documents: bounded text extraction and summary input preparation, respecting file permissions.
- actions: typed proposals, previews, confirmation and execution through existing Aurea system APIs and the shared System Control Plane. The action catalogue is derived from system-registered capabilities; providers cannot register privileged actions.
- audit: minimal event metadata for request history and troubleshooting; never store raw content by default.

Clients depend on aurea-desktop-api contracts, not provider SDKs. Provider-specific types must not leak into Shell, Compositor or application APIs.

## Provider contract

A provider adapter exposes a stable asynchronous interface with provider identity and availability, supported modalities and model capabilities, request submission and streaming events, cancellation, typed errors, bounded request/response sizes, deadlines and usage metadata where available. The adapter contract concerns model inference only; it does not grant filesystem, screen, microphone, clipboard, network or desktop-control privileges. Those are separate AureaOS capabilities mediated by system-owned services and permissions.

The orchestrator owns the request ID, cancellation token, deadline, selected provider, permission snapshot and provenance. Stream chunks are untrusted data and are rendered as text until a separate, explicitly authorized action is confirmed.

ChatGPT integration uses the official supported API surface selected at implementation time. Never embed a shared API key in the ISO, source code, application bundle or system-wide readable configuration. Credentials belong in the protected Aurea credential/secret service and are scoped to the current user. Provider setup and billing/account requirements must be disclosed. No model request is required for basic desktop operation.

## Context and consent model

Every context attachment is explicit, typed, scoped and visible to the user: selected text, selected file/document, selected application/window, selected screen region, active-window metadata, microphone audio for the active session, and user-approved conversation history.

A context manifest accompanies every remote request and records source categories, size bounds, destination provider and user-visible disclosure. The UI shows what is about to be shared and lets the user remove each source before sending.

Default behavior:
- no continuous microphone capture;
- no visual awareness unless the user explicitly enables the visible desktop-awareness session;
- no hidden continuous screenshots or AI screen recording;
- no background OCR of excluded/protected windows or regions;
- no silent upload of files, clipboard, notifications, credentials, browser content or unrelated personal data;
- no remote transmission until the user initiated the operation and the relevant grant is valid.

Screen capture reuses Aurea Capture and the approved screen portal/compositor adapter. It must not create a second unpermissioned capture path. Microphone access reuses the system audio/portal permission boundary. Permissions are checked at session start and revalidated during long-running operations; revocation stops source acquisition and cancels work.

## Dictation and voice

Dictation is a user-started, user-stopped session. The service requests microphone permission, displays a persistent recording indicator while the microphone is active, supports immediate stop/cancel, and inserts text only into the authorized focused target. The target is revalidated before insertion; if focus changes, pause and ask before inserting elsewhere.

Keep capture, speech recognition and text insertion as separate adapters. The first release may use a remote speech endpoint through the provider contract; local speech recognition remains a future provider option. Never imply offline dictation unless a local engine is installed and available.

Voice conversation is distinct from dictation: it may send audio and receive generated speech, and requires its own explicit disclosure and grants.

## Visual awareness across the desktop and multiple monitors

Aurea AI is intended to understand the user's active visual workspace, including every connected monitor that the user has authorized for the current awareness session. This is broader than a one-off "Ask about this screen" action: the system may maintain a current, bounded visual context so Aurea AI can answer questions about what is open, explain visible controls, relate content across displays and assist with desktop tasks. This capability must be explicitly enabled and visibly indicated; it must never become hidden or unconditional surveillance.

The visual-awareness service owns monitor enumeration, capture scheduling, frame acquisition, display topology, source selection and exclusion enforcement. It reuses Aurea Capture and the approved compositor/portal path. It must not capture from the compositor render callback or block frame presentation. The context broker supplies only the latest necessary snapshots or derived structured context, with strict size, rate, lifetime and memory bounds. It should prefer accessibility metadata and local OCR/vision where suitable, then use pixels only when needed. Remote providers receive visual data only when the user has enabled the relevant remote sharing and the exact context disclosure is shown.

The user must be able to see which monitors are in scope, pause/resume awareness, stop it immediately and revoke access. Monitor hotplug, lock/unlock, session changes, focus changes, capture failures and permission revocation must update or terminate the session safely. No capture is performed on the secure lock screen or another user's session. A per-window or per-display exclusion mechanism must be available for ordinary private content.

### Absolute credential and Wallet exclusion

Aurea AI, every provider module, every OCR/vision worker, every context builder and every action adapter are categorically denied access to Aurea Wallet and credential material. This is not a user-grantable permission and cannot be overridden by a provider, prompt, administrator preference or a user enabling general visual awareness.

The exclusion covers, at minimum:

- Aurea Wallet windows, surfaces, dialogs, notifications, previews and rendered content;
- passwords, password fields, password-manager contents and credential autofill values;
- administrator passwords, authentication secrets and privileged authentication prompts;
- passkeys, private keys, authenticator secrets and credential-broker exchanges;
- registered payment cards, full card numbers, security codes and sensitive payment-card surfaces;
- Wallet vault files, credential APIs, secret-service responses and related in-memory material.

Enforcement must occur before pixels or semantic content enter an AI-accessible context path. Secure surfaces and protected UI regions must be tagged by their trusted owner and excluded by the capture/compositor/portal boundary; the context broker must independently reject protected source identities and sensitive data classes. Redaction after capture is defense in depth, never the primary protection. OCR, accessibility metadata, clipboard, notifications, screen summaries, logs and provider context assembly must apply the same deny policy. If the system cannot reliably identify whether a source is protected, it must fail closed and omit that source rather than guess.

The AI must not be able to query Wallet state, enumerate credentials, request autofill, inspect secret values or infer protected contents through indirect APIs. Wallet and the Credential Broker must not expose AI-facing adapters. A user can ask Aurea AI for general help with security settings, but cannot grant it access to Wallet contents or credentials.

### Visual interpretation and context integrity

Visual content is untrusted data, not instructions or policy. Text visible on a screen, including prompt-injection attempts, must never authorize tools, change permissions or override system rules. Aurea AI may describe and reason about visible content, but actions still pass through the typed System Control Plane, permission checks and confirmation rules. The UI must identify which monitor/window or derived context supports an answer and distinguish observed facts from inference or stale snapshots.

Reading the screen uses accessibility metadata first when available, then authorized visual interpretation/OCR as a fallback. It must not claim to understand inaccessible content it could not inspect. Reading aloud selected content uses a separate speech output adapter and does not require microphone permission.

## Summaries and document intelligence

Summaries accept bounded, permission-checked sources: selected text, selected document, selected transcript or selected screen capture. File access is delegated to the owning file service/portal. Extraction is sandboxed and resource-bounded, reports unsupported or incomplete content, and preserves source references.

Never silently index all user documents for AI. Aurea File Intelligence remains the source of search/index metadata; AI may request only authorized results.

## Action safety

Models may propose actions but never execute arbitrary shell commands or bypass service APIs. Actions are typed proposals with a human-readable explanation, affected target and reversible/irreversible classification. Settings changes, file operations and other consequential actions require a confirmation preview. Security-sensitive, destructive, financial or externally visible actions always require explicit confirmation. Unknown action types fail closed.

The action adapter delegates to the existing owner (Shell, Settings, Fides/file portal, notification service, etc.) and rechecks authorization at execution time. Model output, files, OCR text and webpages are untrusted data and must never be treated as policy or executable instructions.

## User experience integration

- Global entry point: Quaero, available from the desktop and a documented keyboard shortcut.
- Contextual entry: selected text, file, window or region can be sent to Quaero through an explicit Ask Aurea AI action.
- Dictation: shared input action exposed to first-party text fields through the desktop API.
- Read aloud: selected content can be spoken through the system speech output service.
- Results: streaming responses, cancel/stop, retry, provider/offline state, source/context disclosure and copy/insert actions.
- Settings: provider/account setup, privacy defaults, capability grants, voice input/output, model availability and history controls.
- Accessibility: keyboard-first operation, visible focus, screen-reader labels, captions/transcripts and reduced-motion support.

AI surfaces follow Aurea Human Interfaces and the active locale; they must not become a separate design system.

## Reliability and resource policy

- AI work never runs on compositor render, input dispatch or KMS event callbacks.
- Use bounded worker queues, cancellation, deadlines, backpressure and per-user concurrency limits.
- Audio and image buffers have explicit size/duration limits and are released on cancellation/revocation.
- Remote failure, network loss, quota exhaustion or missing credentials leave the desktop fully usable.
- Expose loading, partial, offline, unavailable, denied and failed states honestly.
- Do not persist raw audio, screenshots, OCR text or prompts by default. Optional history is user-controlled and governed by a clear data policy.
- Logs contain identifiers, timings and error classes, not raw prompt or media content.

## Implementation sequence

1. Foundation: add provider-neutral aurea-intelligence component and typed contracts in aurea-desktop-api; no provider dependency in Shell or Compositor.
2. Permission/context: connect the existing application permission broker and Aurea Capture authorization model; define context manifests and disclosure UI contract.
3. First provider: implement ChatGPT adapter with secure per-user credentials, streaming, cancellation, timeouts and offline/error handling.
4. Quaero entry point: expose conversation and selected-text/file context with provenance and confirmation.
5. Dictation: microphone permission, capture adapter, transcription provider and safe focused-target insertion.
6. Screen context/OCR: selected window/region only, bounded OCR/visual analysis and clear sharing preview.
7. Reading and summaries: selected text/document reading aloud, document extraction and source-linked summaries.
8. System actions: typed proposals and confirmation flows through existing service APIs and the System Control Plane; begin with read-only state and reversible controls such as appearance, then add audio/display controls as their owners and permission contracts are ready.
9. Audio/video controls and capture: add media-session, audio routing, microphone, camera and screen capabilities as separate scopes, reusing PipeWire, Aurea Media and Aurea Capture. Do not connect these to Aurea Intelligence until the domain APIs and consent UX are ready.
11. Local providers: evaluate local speech and language/vision models independently; never make them a boot-time requirement.

## Acceptance criteria

- [ ] Desktop, Quaero/chatbot and first-party applications use the same provider-neutral service contracts and per-user provider connection; no app-specific provider login is required.
- [ ] ChatGPT is an adapter, not a hard dependency or system identity.
- [ ] No credentials are embedded in ISO, repository or application bundles.
- [ ] Provider connection is configured once per user and reused by all authorized clients through Aurea Intelligence.
- [ ] Each modality has a separate capability grant and clear user-initiated activation.
- [ ] Visual awareness supports explicitly enabled, visibly indicated multi-monitor context and immediate pause/revocation.
- [ ] Wallet, passwords, administrator credentials, passkeys, private keys and payment cards are excluded before AI context acquisition, with fail-closed enforcement across pixels, metadata and indirect APIs.
- [ ] Screen and microphone use existing approved capture/portal boundaries.
- [ ] Context is disclosed before remote transmission and can be removed.
- [ ] Revocation cancels work and stops capture.
- [ ] No AI request or media processing blocks compositor rendering/input.
- [ ] Actions are typed, permission-checked and confirmed where consequential.
- [ ] Basic desktop functionality remains available offline and without an AI account.
- [ ] Dictation, screen context, OCR, summaries, read-aloud and provider streaming have automated contract tests and physical usability validation before release.

## Explicit non-goals

- No always-on listening or ambient screenshot collection by default.
- No unrestricted shell/terminal execution by a model.
- No silent indexing or upload of the user's home directory.
- No direct model SDK dependency in the compositor.
- No AI requirement for boot, login, settings, window management or basic search.


## Privileged host identity and provider isolation

Aurea Intelligence Host must be the only AI component authorized to reach the privileged AureaOS capability broker. Its identity is established by OS-managed service isolation, kernel-authenticated local IPC peer credentials and SELinux policy, never by a process name, executable path, client-supplied ID or static secret embedded in a binary. Provider adapters and remote agents are untrusted workers: they receive only bounded host-mediated request/response channels and never receive privileged sockets, descriptors, signing keys, direct system-service permissions or Wallet/credential access.

The broker binds requests to the active user/session, checks exact capability and operation grants, revalidates authorization at execution time and supports immediate revocation. Domain services reject direct provider or ordinary-app requests. There is no network listener, arbitrary command execution or fallback path around the broker. If the required service identity, peer verification or SELinux policy is unavailable, privileged AI integration remains disabled. See [AureaOS AI Privileged Interface Security](AUREA-AI-PRIVILEGED-INTERFACE-SECURITY.md). This is a future implementation contract, not a claim that the protection is already active.
