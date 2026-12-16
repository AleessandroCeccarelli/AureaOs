<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Intelligence — System AI Architecture

## Status

Approved product direction and implementation contract. AureaAI supports two execution paths: online inference through the user's configured ChatGPT connection, and offline inference through an on-device model. This document defines integration boundaries; it does not claim that either inference adapter, speech engine, OCR pipeline or graphical AI surface is implemented.

## Third-party application integration

Aurea Intelligence is intended to be available to authorized third-party applications through the public AureaOS API. Application contracts remain independent of provider-specific SDK types. When online, Roma connects to ChatGPT; when offline, the trusted Host routes inference to an installed local model. Applications may submit bounded, user-authorized inference requests and may optionally publish typed app-owned actions and context providers for system experiences. They never receive the trusted host identity, provider credentials or privileged system-control channel. The complete developer API, capability model, macOS/Windows research and EU privacy requirements are defined in [Aurea Intelligence — Third-Party Developer API and Permission Model](AUREA-INTELLIGENCE-THIRD-PARTY-DEVELOPER-API.md).

## Product direction

**Aurea Intelligence is not an AI model. It is AureaOS's system integration, capability, context, privacy and authorization layer.** ChatGPT supplies online model intelligence, while an on-device model supplies local inference when the system is offline or the user chooses local processing. Aurea Intelligence owns backend selection and exposes only the system and application capabilities that the current user/session is allowed to use.

Aurea AI is the optional system command console and policy gateway. AureaOS publishes typed capabilities; Aurea AI filters and authorizes them; the Provider Contact Bus transports bounded messages; and an attached Provider Package encapsulates all provider-specific APIs, authentication, streaming and protocol details. ChatGPT/OpenAI is the online provider package; a separate local-inference package runs an installed model without network access. Both attach through the same provider-neutral host boundary and neither changes AureaOS capability APIs. The bus is transport only: it never owns permissions or system authority. See the [approved bilingual Roma provider architecture](AUREAOS-ROMA-CHATGPT-INTEGRATION-AND-CAPABILITY-BUS.md) / [Italian edition](AUREAOS-ROMA-CHATGPT-INTEGRATION-AND-CAPABILITY-BUS.it.md). See [AureaOS Roma — ChatGPT Integration and Capability Bus](AUREAOS-ROMA-CHATGPT-INTEGRATION-AND-CAPABILITY-BUS.md).

Provider/account setup is per user and system-wide. Quaero, the desktop assistant and authorized apps share the same Host connection; applications do not log in to OpenAI independently and cannot choose a provider per request. The Host owns authentication, quota/error reporting, disclosure and cancellation. The OpenAI account path must distinguish Sign in with ChatGPT eligibility from API-key configuration and explain that ChatGPT subscription billing and API billing are generally separate.

Aurea Intelligence also separates AI-provider connectivity from operating-system capabilities. A provider module does not receive arbitrary access to the machine. When an operation needs files, microphone, screen content, clipboard or a desktop action, it requests the corresponding typed capability through AureaOS APIs and the system permission broker. AureaOS supplies only the authorized interface and scope. If access is not granted, unavailable or unsupported, the operation must report that clearly; the provider cannot bypass the boundary. This makes access behavior consistent across providers instead of depending on what an individual AI agent happens to be able to access.

Aurea Intelligence is not a hard dependency for boot, login, input, search or basic desktop operation.

Aurea Intelligence is the intelligence and orchestration engine behind Quaero, AureaOS's global search identity. It interprets Quaero requests, coordinates local search services and online adapters, invokes deterministic tools, and uses the configured AI provider to read, explain, summarize and combine user-authorized results. Quaero owns the visible global-search experience and exposes Aurea Intelligence results through its Dock and Launcher entry points; it is not a separate search brain. Quaero can be delivered initially as a standalone service against provider-neutral contracts, with its Aurea Intelligence attachment added without changing its public interaction model. Aurea Intelligence owns the ChatGPT connection lifecycle, query/search orchestration, context assembly, privacy policy, capability authorization and audit metadata. Local search services remain separate and return bounded, permission-scoped results. The compositor remains a renderer and input/window authority; it must never call a model or upload screen content itself.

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
| ai.clipboard-context | Read the current clipboard selection for a single, user-requested AI task | User explicitly invokes an action such as “Explain/Summarize clipboard”; one-shot grant |
| ai.accessibility | Describe selected visual content and assist reading | User invokes an assistive action |
| ai.desktop-actions | Propose safe settings, navigation and application actions | User request and confirmation |

Capabilities are separate. Dictation does not imply ambient microphone access. Screen context does not imply continuous desktop capture. Read-aloud does not imply permission to inspect unrelated windows.

### Clipboard context — explicit AI integration boundary

The shared Clipboard remains an OS-owned service used by every application. Aurea Intelligence may consume it only through a narrow, typed context adapter owned by the trusted Host; provider adapters, remote agents and ordinary applications never receive the Clipboard provider, its IPC socket or a subscription to selection-change events.

The `ai.clipboard-context` capability is distinct from ordinary `ClipboardRead` and from `ClipboardHistoryRead`. It authorizes only a one-shot read of the current selection for the exact task the user initiated. It never grants background monitoring, automatic context attachment, clipboard-history access, or access to another session. The Host revalidates the grant and current offer at read time, applies size/MIME limits, and records only minimal audit metadata.

The Clipboard classification is authoritative input to this boundary:
- `General` content may be supplied to the selected AI task after explicit user invocation and a clear local/remote destination disclosure.
- `Sensitive` and `Ephemeral` content are categorically excluded from AI context, including local inference. No prompt, provider request or user-granted general AI permission may override this exclusion.
- Missing, stale, unknown or unsupported classification fails closed: the content is not supplied.

Clipboard history is never an AI context source. The Host does not enumerate, search, subscribe to or read retained history. If the user wants AI to process a past item, the user must first restore/select that item as the current Clipboard content through the ordinary Clipboard UI, after which the same one-shot rules apply.

Remote processing requires a separate `AiRemoteProcessing` grant and a pre-send disclosure that identifies the configured provider and the selected Clipboard content as an outgoing source. Local inference does not imply remote permission. The user can cancel before transmission; revoking either grant cancels the pending read/request and prevents subsequent chunks from being forwarded.

AureaAI does not need write access to the Clipboard. To copy an AI result, the user invokes the ordinary system “Copy” action on that result; the UI writes it through the normal application Clipboard API under the user's action. This keeps model output from silently replacing user content.

The Clipboard service must not trust a classification supplied solely by an AI client. Classification is attached by the originating trusted UI/application path, preserved across IPC, and checked by the Host adapter before payload bytes are exposed. A classification downgrade or missing provenance is rejected.

## Architecture and ownership

Keep implementation modular. Aurea Intelligence is intended to become the stable host and contract boundary; the ChatGPT adapter is a replaceable integration, not an owner of system resources. The host, orchestrator and provider adapters remain implementation work. Proposed modules, initially within a small aurea-intelligence workspace component unless a concrete process boundary requires otherwise:

- bridge: private, versioned provider protocol shared by remote and on-device inference backends.
- account: per-user ChatGPT connection, protected credentials/tokens, connection status, entitlement and billing disclosure, shared by authorized AureaOS clients; local inference does not require an online account.
- providers/chatgpt: online adapter for supported ChatGPT API protocol translation.
- providers/local: on-device model discovery, installation/availability, loading, bounded inference, cancellation and resource management; no credentials or network dependency.
- orchestrator: query interpretation and search/tool planning, local and online adapter coordination, ChatGPT request lifecycle, retries, cancellation, timeouts, streaming and bounded concurrency; provider switching is not exposed to application clients.
- search: provider-neutral coordination contracts for application, settings, file and web retrieval; delegates actual indexing/query execution to isolated local or online adapters and preserves source provenance.
- context: typed context sources and explicit context assembly; no ambient unrestricted desktop scrape.
- permissions: capability checks, consent, session grants, revocation and operation-time revalidation through the Aurea permission broker. This is the only route for provider modules to use protected OS capabilities; providers never receive ambient or unrestricted desktop access.
- privacy: data classification, redaction, disclosure summary, retention policy and local/remote routing.
- speech: microphone session, audio framing, speech recognition and text insertion adapters.
- screen: user-selected screen/window capture, OCR and structured visual context.
- documents: bounded text extraction and summary input preparation, respecting file permissions.
- actions: typed proposals, previews, confirmation and execution through existing Aurea system APIs and the shared System Control Plane. The action catalogue is derived from system-registered capabilities; providers cannot register privileged actions.
- audit: minimal event metadata for request history and troubleshooting; never store raw content by default.

Clients depend on aurea-desktop-api contracts, not the OpenAI SDK. OpenAI-specific types must not leak into Shell, Compositor or application APIs.

## Provider contract

A provider adapter exposes a stable asynchronous interface with ChatGPT connection identity and availability, supported modalities and model capabilities, request submission and streaming events, cancellation, typed errors, bounded request/response sizes, deadlines and usage metadata where available. The adapter contract concerns model inference only; it does not grant filesystem, screen, microphone, clipboard, network or desktop-control privileges. Those are separate AureaOS capabilities mediated by system-owned services and permissions.

The orchestrator owns the request ID, cancellation token, deadline, selected execution backend, permission snapshot, search plan and provenance. Backend routing is a Host policy: it may use ChatGPT online or the installed local model offline, and must report when neither is available. Search adapters never receive provider credentials and never bypass the local permission boundary. Stream chunks are untrusted data and are rendered as text until a separate, explicitly authorized action is confirmed.

ChatGPT integration uses the official supported API surface selected at implementation time. Never embed a shared API key in the ISO, source code, application bundle or system-wide readable configuration. Credentials belong in the protected Aurea credential/secret service and are scoped to the current user. Provider setup and billing/account requirements must be disclosed. Local inference uses a model installed and managed by AureaOS, runs on-device and must not require network access or an online account. No model request is required for basic desktop operation.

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

Keep capture, speech recognition and text insertion as separate adapters. The online voice path may use approved ChatGPT Realtime/audio interfaces where supported. Offline dictation and voice conversation require separately installed local speech/audio models and explicit availability; the presence of a local text model alone must never imply that local speech is available.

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
- Results: streaming responses, cancel/stop, retry, active online/local mode and backend availability, source/context disclosure and copy/insert actions.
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

1. Foundation: establish the Aurea Intelligence Host, private provider bridge and typed contracts in aurea-desktop-api, including explicit online/local runtime state; no provider SDK dependency in Shell or Compositor.
2. Permission/context: connect the existing application permission broker and Aurea Capture authorization model; define context manifests and disclosure UI contract.
3. Online backend: implement the ChatGPT adapter with secure per-user credentials, streaming, cancellation, timeouts and remote-disclosure handling.
4. Offline backend: implement local model discovery, installation/availability, loading, bounded inference, streaming and cancellation without network access; expose hardware/resource constraints honestly.
4. Quaero entry point: expose conversation and selected-text/file context with provenance and confirmation.
5. Dictation: microphone permission, capture adapter, transcription provider and safe focused-target insertion.
6. Screen context/OCR: selected window/region only, bounded OCR/visual analysis and clear sharing preview.
7. Reading and summaries: selected text/document reading aloud, document extraction and source-linked summaries.
8. System actions: typed proposals and confirmation flows through existing service APIs and the System Control Plane; begin with read-only state and reversible controls such as appearance, then add audio/display controls as their owners and permission contracts are ready.
9. Audio/video controls and capture: add media-session, audio routing, microphone, camera and screen capabilities as separate scopes, reusing PipeWire, Aurea Media and Aurea Capture. Do not connect these to Aurea Intelligence until the domain APIs and consent UX are ready.
10. Provider bridge qualification: verify detach, cancellation, credential revocation and desktop independence; Roma ships no second provider.

## Acceptance criteria

- [ ] Desktop, Quaero and first-party applications use the same Aurea Intelligence contracts and per-user Host; no app-specific provider login is required.
- [ ] Online inference uses the configured ChatGPT connection; offline inference uses an installed on-device model through the same Host boundary.
- [ ] Network loss can switch to local inference when a compatible local model is ready, without silently sending local context to a remote provider.
- [ ] No credentials are embedded in ISO, repository or application bundles.
- [ ] The ChatGPT connection is configured once per user and reused by all authorized clients through Aurea Intelligence.
- [ ] Each modality has a separate capability grant and clear user-initiated activation.
- [ ] Visual awareness supports explicitly enabled, visibly indicated multi-monitor context and immediate pause/revocation.
- [ ] Wallet, passwords, administrator credentials, passkeys, private keys and payment cards are excluded before AI context acquisition, with fail-closed enforcement across pixels, metadata and indirect APIs.
- [ ] Screen and microphone use existing approved capture/portal boundaries.
- [ ] Context is disclosed before remote transmission and can be removed.
- [ ] Revocation cancels work and stops capture.
- [ ] No AI request or media processing blocks compositor rendering/input.
- [ ] Actions are typed, permission-checked and confirmed where consequential.
- [ ] Basic desktop functionality and local Quaero search remain available offline and without an AI account.
- [ ] Local AI inference works with networking disabled when a compatible local model is installed and ready.
- [ ] Online and local backend availability are separately visible; missing local models and unavailable remote services are reported honestly.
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


## Quaero relationship and file-reading workflow

Quaero is the user-facing global search identity of AureaOS and the primary surface through which users interact with Aurea Intelligence. It is not an independent search engine that happens to call AI afterward. Aurea Intelligence is responsible for interpreting a query, coordinating retrieval and tools, and applying AI reasoning to authorized results. Quaero presents the work and keeps the experience coherent across the Dock's centered panel and the Launcher's integrated search field.

The initial Quaero service may operate independently while Aurea Intelligence is being implemented. Its request and result contracts must already match the future Aurea Intelligence boundary; do not create a second intent router or duplicate provider logic inside Quaero.

For a file query, Aurea Intelligence asks the permission-scoped local file-search service for matching items. Search results alone do not authorize reading the files. After the user selects a result and authorizes content access, Aurea Intelligence obtains bounded extracted text through the document capability, applies disclosure and privacy policy, and submits only the selected content to the configured provider when remote AI processing is needed. It returns the summary or analysis to Quaero with source references. This workflow must never silently upload home-directory content, clipboard data or unrelated files.
