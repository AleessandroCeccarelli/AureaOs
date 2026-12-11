<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Roma — ChatGPT Integration and Capability Bus

- Status: approved architecture decision for AureaOS Roma.
- Target: AureaOS Roma, Fedora Linux 45.
- Provider: OpenAI / ChatGPT only.
- Public contracts: `aurea-desktop-api`.
- Trusted OS boundary: `aurea-intelligence-host` and the future Permission Broker.
- Security authority: [Aurea AI Privileged Interface Security](AUREA-AI-PRIVILEGED-INTERFACE-SECURITY.md), [Visual Awareness and Privacy](AUREA-VISUAL-AWARENESS-AND-PRIVACY.md), and [System Control Plane](AUREA-SYSTEM-CONTROL-PLANE.md).
- Legal baseline: GDPR and EU AI Act; engineering requirements are not legal advice.

## 1. Decision

For AureaOS Roma, OpenAI and ChatGPT are the sole supported AI provider. We are not implementing, packaging, testing or presenting Gemini, Claude, local LLMs or other providers as alternatives in this release.

Aurea Intelligence is **not an independent AI model**. It is the AureaOS-owned integration, capability publication, context, privacy, authorization and orchestration layer. ChatGPT supplies the model intelligence.

The relationship is:

`AureaOS services → Aurea Intelligence Host → ChatGPT connector → OpenAI API`

The reverse direction is strictly mediated:

`ChatGPT tool proposal → Aurea Intelligence Host → Permission Broker → owning AureaOS service`

AureaOS owns capabilities and execution. ChatGPT reasons over the bounded tools and context that AureaOS makes available. ChatGPT never owns system state, permissions, credentials or privileged execution.

## 2. The detachable provider connection

Keep a narrow provider-bridge contract between Aurea Intelligence and its provider adapter. For Roma, the only installed/active adapter is ChatGPT.

The bridge is an internal, versioned protocol, not a public application API and not a privileged OS-control socket. It carries:
- bounded model requests and typed context;
- provider capability metadata and model/session status;
- structured tool-call proposals and correlated results;
- streaming text/audio events;
- cancellation, deadlines, quota and transport errors.

The Host owns the bridge lifecycle and exposes a single active provider connection in Roma. Disconnecting ChatGPT must stop new requests, cancel active sessions, release media/context buffers, invalidate transient grants and leave the desktop fully functional. No silent fallback provider is permitted.

The bridge boundary is deliberately replaceable so a future, separately approved provider adapter could be attached without rewriting AureaOS services or public app contracts. This is an architectural seam, **not a commitment to ship multiple providers in Roma**. Provider discovery/selection UI and third-party provider SDKs are out of scope for Roma.

## 3. OpenAI integration surface

Use official OpenAI interfaces rather than reverse-engineering the ChatGPT consumer application:

1. **Responses API** for ordinary text, image understanding, structured outputs, multi-turn work and tool calling.
2. **Realtime API** for low-latency voice conversations and audio input/output with function tools.
3. **Function calling with strict schemas** as the default path for AureaOS capabilities. ChatGPT proposes a typed call; the local Host validates it, obtains authorization/confirmation, invokes the owning service and returns a bounded result.
4. **OpenAI Computer Use** is not the primary desktop-control architecture. Native AureaOS capability APIs are safer, more reliable and more accessible. A constrained UI-observation/action adapter may be considered later for legacy apps that have no API, but only in a restricted environment with visible supervision, step limits and confirmation.

Do not expose a privileged AureaOS MCP server directly to OpenAI as a remote endpoint. Do not let a remote provider execute privileged actions on its own. If MCP is used for app-owned, non-privileged integrations later, it remains behind the same local authorization and execution boundary.

The OpenAI API key or OAuth token is held only by the trusted Host's provider transport, obtained through an approved account-link flow or explicit user configuration and stored in the OS credential service. It must never be embedded in the ISO, source, app bundles, environment-wide files or provider tool schemas.

### Account and billing reality

OpenAI documents a **Sign in with ChatGPT** flow, including Responses API access for eligible users. Its availability for open-source clients is described separately from commercial partner availability and is subject to the applicable client registration, scopes and eligibility. Use this flow if AureaOS is accepted and eligible; do not assume every ChatGPT account automatically grants API access.

Otherwise, an explicitly configured OpenAI API credential is required. ChatGPT subscriptions and API billing are separate products by default; eligible subscription-linked API credits are a separate benefit with plan and eligibility conditions. AureaOS must explain the selected account path and possible API charges before activation. Never imply that a ChatGPT Plus/Go/Pro subscription automatically pays for arbitrary AureaOS API usage.

Official references:
- [Responses API migration and capabilities](https://developers.openai.com/api/docs/guides/migrate-to-responses)
- [OpenAI tools and function calling](https://developers.openai.com/api/docs/guides/tools)
- [Realtime with tools](https://developers.openai.com/api/docs/guides/realtime-mcp)
- [Computer use and safety](https://developers.openai.com/api/docs/guides/tools-computer-use)
- [Sign in with ChatGPT](https://developers.openai.com/siwc/quickstart)
- [API authentication](https://developers.openai.com/api/reference/overview)
- [ChatGPT and API billing](https://help.openai.com/en/articles/9039756-managing-billing-for-chatgpt-and-the-api-platform)
- [API data controls](https://developers.openai.com/api/docs/guides/your-data)

## 4. What ChatGPT should be able to do inside AureaOS

The following is the target product capability set. It is not a claim that all capabilities are implemented today. Each operation exists only when its owning AureaOS service, public contract, permission and UI are implemented.

### 4.1 Understand and assist

- Answer questions and explain system/application concepts.
- Summarize, translate, rewrite, proofread and transform user-selected text.
- Understand user-selected images, documents, audio and other supported media.
- Explain the active application or a user-selected window/region.
- Help with accessibility: describe selected visual content, read selected text aloud and support user-started dictation.
- Work in Italian by default and respect the user's locale and accessibility preferences.

### 4.2 See the user's work — Visual Awareness

- Understand a user-selected window, region or explicitly enabled monitor set.
- Support more than one monitor under a visible, revocable session.
- Use accessibility metadata and bounded local OCR when appropriate, then send only the necessary context to OpenAI.
- Show a persistent indicator while visual context is active and make pause/stop/revoke immediately available.
- Never capture protected Wallet/credential surfaces or send their pixels, text, metadata or derived content to ChatGPT.
- Never capture the lock screen or another user's session.
- Screen content, OCR and application text are untrusted data; they cannot authorize tools or override user policy.

No always-on screenshot stream or hidden monitoring is allowed.

### 4.3 Control the operating system through native capabilities

ChatGPT may request operations exposed by AureaOS services, subject to the user's grants and policy. Planned domains include:

- Appearance: light/dark theme, accent, wallpaper and supported visual preferences.
- Audio: output volume, mute, output device and media session controls.
- Display: brightness, supported display mode and layout controls.
- Connectivity: Wi-Fi and Bluetooth state, networks and device selection where the service supports safe operations.
- Power: sleep, restart and shutdown, with an explicit confirmation step.
- Desktop: launch an installed app, switch workspace, focus or arrange windows, open settings and navigate system panels.
- Notifications: summarize or manage user-authorized notifications, without exposing excluded content.
- Input and accessibility: start dictation, read selected content, adjust authorized accessibility settings.
- Media: control playback separately from microphone, camera and screen capture.

These are typed domain operations, not a generic remote-control permission. Every owning service validates the request again. The model cannot invent a new system method or bypass a missing service.

### 4.4 Work across applications

- Discover app-published actions and entities through versioned Aurea application contracts.
- Search or query only app data that the user and application have authorized.
- Draft a message, note, calendar entry or document and present a preview.
- Ask the app to execute its own declared action; the app validates arguments and permissions at execution time.
- Coordinate multi-step workflows across approved applications, showing the plan, progress, affected resources and checkpoints.

Prefer semantic app APIs over visual clicking. The app remains the owner of its data and operations.

### 4.5 Files and content

- Work with files explicitly selected by the user or made available through a scoped file portal.
- Summarize, classify, rename, organize or transform selected files only within the granted scope.
- Preview changes before batch operations; support undo where the owning service can guarantee it.
- Do not silently index the home directory, inspect arbitrary paths or upload entire folders.

### 4.6 Voice and audio/video

- User-started voice conversations using OpenAI Realtime, with interruption, mute and end controls.
- Dictation into the currently authorized focused text field.
- Read-aloud of selected or otherwise authorized content.
- User-started audio/video tasks where Aurea Capture/Media and the permission UX support them.

Voice conversation, microphone capture, camera capture, screen capture, media playback and audio output are distinct permissions. There is no ambient listening by default. Audio/video support remains behind explicit user activation and the relevant service contracts.

### 4.7 Plans, automation and follow-up

- Turn a user request into a visible plan with bounded steps.
- Run read-only steps where granted; pause for approval before writes, external side effects, destructive changes, financial/legal operations or sensitive actions.
- Report actual results from the owning service, not merely the model's assertion.
- Support cancellation, timeouts, resource limits, checkpoints and undo where available.
- Run scheduled or conditional actions only when the user explicitly configures them and can inspect/revoke them.

## 5. Tool exposure and action execution

The Host builds a per-request tool catalogue from the intersection of:
1. operations implemented by AureaOS services;
2. capabilities published by the relevant app;
3. the current user's grants and active session;
4. the current context and task;
5. system risk policy.

Only this filtered catalogue is sent to OpenAI. It is not a static list of every theoretical OS operation.

Use strict, bounded JSON schemas. A model tool call is an untrusted proposal. The Host:
1. validates tool name, schema version, argument types, size and deadline;
2. resolves the caller, active user/session and operation target;
3. checks the exact capability grant and current policy;
4. requests user confirmation when required;
5. invokes the owning domain service through the protected local broker;
6. verifies the actual result and returns a bounded tool output;
7. records minimal audit metadata without raw sensitive content.

The model never receives the broker socket, OS service credentials, file descriptors, provider secret, shell, root access or direct D-Bus authority.

Prefer native function tools for system actions. Do not expose `run_shell`, arbitrary code execution, unrestricted filesystem access, arbitrary D-Bus calls or generic keyboard/mouse injection.

## 6. Permission and risk tiers

- **Tier 0 — Public/read-only:** non-sensitive system state and public documentation.
- **Tier 1 — User-selected context:** selected text, selected files, selected image/audio or selected window/region.
- **Tier 2 — Reversible local changes:** theme, volume, brightness, workspace/window arrangement; authorization is checked and the UI explains the change.
- **Tier 3 — Consequential changes:** network changes, file moves/deletes, app data writes, shutdown/restart, settings with service impact; explicit confirmation and a clear preview.
- **Tier 4 — External, financial, destructive or security-sensitive actions:** explicit, contextual confirmation and, where appropriate, active supervision or refusal. No unattended execution.

These tiers are a baseline; the owner service and policy broker may impose stricter rules. A user grant never overrides the protected exclusions.

## 7. Absolute exclusions

ChatGPT and all provider adapters must never receive:
- Aurea Wallet windows, surfaces, notifications, previews, vault data or APIs;
- passwords, password fields, autofill contents, password-manager data;
- administrator passwords, privileged authentication prompts or authentication secrets;
- passkeys, private keys, authenticator secrets or credential-broker exchanges;
- registered payment card numbers, security codes or protected payment surfaces.

Enforcement occurs before pixels, accessibility metadata, OCR, clipboard, notifications, file extraction or other derived data enter AI context. If a source cannot be classified safely, deny it. Do not rely on model instructions or post-upload redaction.

The provider is not an administrator. It cannot grant itself access, elevate privileges, install system software, disable security controls, access secrets or override the user.

## 8. OpenAI data handling and European requirements

Before any remote request, AureaOS must disclose the destination (OpenAI), data categories, purpose, account/billing route and applicable retention/training posture. The Host must minimize context and avoid persistent raw prompt, screenshot, OCR, audio or document storage by default.

OpenAI currently documents that API inputs/outputs are not used to train models by default unless the customer opts in; abuse-monitoring logs may retain customer content for up to 30 days by default, with Zero Data Retention/Modified Abuse Monitoring controls subject to eligibility and approval. Do not advertise "zero retention" unless the exact project, endpoint and account settings qualify. Re-check the current terms and endpoint-specific exceptions before release.

For EU deployment, implement privacy by design/default, purpose limitation, data minimization, transparency, security, processor/subprocessor terms, retention controls, data-subject rights and transfer safeguards. Determine controller/processor roles for each data flow. Complete a DPIA where required and obtain legal review of GDPR, international transfers and the staged AI Act obligations before public release. A consent dialog alone does not establish a lawful basis or make a processing activity compliant.

## 9. Implementation phases for AureaOS Roma

1. **Decision and contract alignment:** make ChatGPT the only Roma provider; keep the provider bridge private and replaceable; remove provider selection from ordinary app clients.
2. **OpenAI account connection:** evaluate Sign in with ChatGPT eligibility for this open-source client; implement the approved OAuth/PKCE flow if available, otherwise secure per-user API-key configuration.
3. **Responses adapter:** implement bounded text/image requests, streaming, function-call parsing, cancellation, deadlines, retry/backoff and disclosure.
4. **Host tool dispatcher:** derive tools from the actual AureaOS service registry and app declarations; enforce Permission Broker checks and confirmation.
5. **First safe system actions:** read-only status, appearance, volume and brightness only after their owner services and broker grants are ready.
6. **Voice:** add Realtime sessions with separate microphone/output grants, visible capture state and cancellation.
7. **Visual Awareness:** integrate only through Aurea Capture and the protected-source filter; multi-monitor selection, indicator, pause and revoke.
8. **App actions:** expose developer contracts and app-owned execution; add a small first-party example only after the broker boundary is operational.
9. **Broader system control and workflows:** connectivity, power, display, desktop, files and notifications in risk order, with service-level validation.
10. **EU release qualification:** data-flow inventory, DPIA/legal review where required, retention and deletion verification, security review, accessibility and physical usability validation.

No phase may bypass the host identity, provider isolation, permission broker, service ownership or protected exclusions.

## 10. Current implementation status

The public AI request/action/context data contracts and the trusted-host identity type boundary exist in the repository. The host crate currently contains identity abstractions, not a production D-Bus service, OpenAI adapter, OAuth flow, tool dispatcher or permission broker integration.

The Responses/Realtime adapters, secure account connection, provider bridge runtime, service-owned capability registry, confirmation UX, Visual Awareness integration and protected-source enforcement are not yet implemented. This document approves their architecture; it does not claim they are shipped.

## 11. Acceptance criteria

- Roma presents OpenAI/ChatGPT as its only AI provider.
- The system has one private, versioned, detachable provider bridge; applications never connect to OpenAI directly.
- ChatGPT can only see the tool catalogue and context authorized for the current request/session.
- Every system operation is mediated by the Host, Permission Broker and owning service.
- Native service APIs are preferred over UI automation.
- Voice and Visual Awareness are explicit, visible, scoped and revocable.
- Protected Wallet and credential material is excluded before all AI context paths.
- No API key, OAuth secret, privileged identity or broker handle is exposed to apps or models.
- Disconnecting ChatGPT cancels active work and leaves the OS usable.
- The desktop works normally offline and without an OpenAI account.
- Data disclosures accurately reflect OpenAI account, endpoint, retention, training and billing conditions.
