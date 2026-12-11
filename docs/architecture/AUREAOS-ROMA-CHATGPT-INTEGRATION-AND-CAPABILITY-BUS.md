<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Roma — Aurea AI, Provider Packages and Contact Bus

- Status: approved architecture decision for AureaOS Roma.
- Target: AureaOS Roma, Fedora Linux 45.
- Initial provider package: OpenAI / ChatGPT.
- Future direction: detachable provider packages behind one stable contract; no additional provider is committed for Roma.
- Public application contracts: `aurea-desktop-api`.
- Language: English master; see the [Italian edition](AUREAOS-ROMA-CHATGPT-INTEGRATION-AND-CAPABILITY-BUS.it.md).
- Security and privacy: this decision is governed by the [Aurea AI Privileged Interface Security](AUREA-AI-PRIVILEGED-INTERFACE-SECURITY.md), [Visual Awareness and Privacy](AUREA-VISUAL-AWARENESS-AND-PRIVACY.md), and [System Control Plane](AUREA-SYSTEM-CONTROL-PLANE.md) contracts.

## 1. Product decision

Aurea AI is a **system command console and capability gateway**, not an independent AI model. It is an optional AureaOS system feature that the user can enable or completely disable from Settings.

AureaOS publishes the system capabilities that may be used. Aurea AI presents and governs those capabilities, applies the AureaOS security and privacy policy, and mediates every request. An attached provider supplies the intelligence that understands the user's request and proposes commands. The provider never decides what permissions exist.

The approved relationship is:

`AureaOS capabilities and services → Aurea AI (policy and permissions) → Provider Contact Bus → attached Provider Package → AI provider`

For Roma, the first attached package is ChatGPT/OpenAI. Future packages may connect other providers without changing AureaOS capability contracts or the Aurea AI permission model.

## 2. Responsibilities and authority

| Layer | Responsibility | Must not do |
|---|---|---|
| AureaOS services | Own system state, capabilities and execution; expose typed, versioned interfaces. | Delegate ownership of system state or security policy to a provider. |
| Aurea AI | Optional system command console; discovers available capabilities; applies policy, grants, consent, confirmation, context filtering and request validation. | Become a model, trust provider output, or allow a provider to grant itself permissions. |
| Provider Contact Bus | Detachable, versioned communication channel for requests, context, streamed responses, structured proposals, results, cancellation and status. | Own permissions, credentials policy, system capabilities or privileged execution. |
| Provider Package (the “box”) | Encapsulate everything specific to one provider: supported API clients, protocol translation, authentication flow, model metadata, streaming and provider errors. | Bypass Aurea AI, expose privileged OS interfaces, or independently execute system operations. |
| AI provider | Interpret the user's request, reason over the context and tools supplied to it, and return responses or structured action proposals. | Directly access OS services, permission grants, secrets or privileged IPC. |

**Authority is never transferred to the provider.** AureaOS owns and executes capabilities. Aurea AI owns the policy decision and permission mediation. The bus only transports messages. The provider only supplies model intelligence.

## 3. Settings and user lifecycle

Aurea AI must have a dedicated, discoverable area in System Settings.

- **Master switch:** Enable or disable Aurea AI completely. When disabled, the system must not send AI requests, maintain provider sessions, capture AI context or accept provider-originated proposals.
- **Provider management:** Show the currently attached provider package, connection state and supported features. Roma initially offers ChatGPT only.
- **Connect / login:** Start the provider's supported authentication flow, preferably through the system browser when the provider supports it. The user authenticates directly with the provider and uses their own eligible account, plan and applicable API entitlements.
- **Disconnect / logout:** Revoke or clear the local provider connection, cancel active requests, close streams, release transient context and invalidate session grants. The desktop and OS continue to work normally.
- **Switch package:** A future provider can be detached and another compatible package attached. This must not require changes to the OS capability APIs or user permission model.
- **Disclosure:** Before activation, explain provider identity, account path, data leaving the device, applicable provider retention/training terms and possible charges.

A ChatGPT subscription must not be represented as automatically including API usage. The package must follow the actual OpenAI authentication and API entitlement route available to the user and disclose any separate API billing. AureaOS does not set provider prices, account plans or provider-side data policies.

Disabling Aurea AI is a genuine off state, not merely a hidden UI toggle. Non-AI OS functionality remains available.

## 4. Provider packages: detachable “boxes”

Each provider integration is packaged behind a stable Provider Package Contract. A package is a replaceable implementation unit, not a second authority layer.

The package contract should cover:

- package identity, version and compatibility range;
- provider identity and supported model/features metadata;
- browser-based or otherwise provider-approved account connection and logout;
- secure credential/token hand-off and storage integration;
- request submission, streaming response events and structured tool-call proposals;
- supported modalities (text, image, audio and future media);
- cancellation, deadlines, bounded concurrency and payload limits;
- quota, usage, billing-related notices and provider errors;
- provider-specific retention/training/region disclosures where known;
- health, connection status and clean shutdown.

Provider-specific SDKs, API schemas and authentication details stay inside the package. They must not leak into AureaOS services, Shell, compositor or public application SDKs.

The package must not contain a shared secret embedded in its binary. Credentials are user-scoped, protected by the OS credential service, and accessible only to the trusted package/host path that requires them. The package receives no system-control credential, privileged broker handle or ambient OS authority.

For Roma, implement and expose only the ChatGPT package. The contract is designed for later replacement, but do not ship dormant alternative-provider implementations or advertise availability that does not exist.

## 5. Provider Contact Bus

The Provider Contact Bus connects Aurea AI to the currently attached provider package. It is a transport and lifecycle boundary, not a policy engine.

It carries only bounded, typed messages:
- inference requests and approved context attachments;
- provider capability and connection status;
- streamed text/audio output and structured response events;
- proposed tool/action calls with schema and correlation identifiers;
- bounded results returned after Aurea AI authorization and OS execution;
- cancellation, deadlines, errors and lifecycle events.

The bus must be versioned, authenticated between trusted local components, resource-bounded and isolated from ordinary third-party applications. It must not expose provider credentials or privileged OS sockets to applications. A provider package cannot use the bus to call arbitrary system methods.

The direction of an operation is always:

1. AureaOS advertises available typed capabilities to Aurea AI.
2. Aurea AI filters them using the active user, session, policy, permissions and task.
3. Aurea AI sends only the permitted tool descriptions and necessary context through the bus.
4. The provider returns a response or an untrusted structured proposal.
5. Aurea AI validates the proposal and checks authorization again.
6. The owning AureaOS service validates and executes the operation.
7. Aurea AI returns a bounded result through the bus to the provider when needed.

No provider proposal is an authorization. Tool availability is computed per request, not granted as a permanent global permission.

## 6. Capability publication and permissions

AureaOS owns domain capabilities and exposes them through typed, versioned contracts. Aurea AI is the only AI-facing policy gateway. A capability is visible to the provider only when its owning service exists and the current policy permits it.

Capability families may include:
- appearance: light/dark theme, accent and supported personalization;
- audio: output volume, mute, routing and media sessions;
- display: brightness, supported resolution, refresh and layout operations;
- connectivity: Wi-Fi and Bluetooth operations supported by their services;
- power: lock, sleep, restart and shutdown, with appropriate confirmation;
- desktop: launch installed applications, switch workspaces, focus and arrange windows, navigate settings;
- notifications: user-authorized reading and management;
- accessibility and text: selected content, dictation and read-aloud;
- files and applications: only user-selected or explicitly scoped resources and app-published actions;
- visual awareness: explicitly enabled monitor/window/region context;
- audio/video capture: separately granted microphone, camera and screen-capture operations.

A permission to use AI is separate from permissions to access files, screen, microphone, camera, clipboard, notifications or system controls. Playback is distinct from microphone capture; media viewing is distinct from camera/screen capture.

Use declaration, system policy, user consent and operation-time authorization. Risky, destructive, externally visible, financial or security-sensitive actions require contextual confirmation or must be refused. The owning service independently validates every operation.

## 7. Context, visual awareness and protected information

Context is explicit, typed, scoped, disclosed and revocable. No provider receives ambient access to the desktop, home directory, clipboard, microphone or notifications.

Visual awareness may cover one or more monitors selected by the user for an active session. It requires a visible indicator and immediate pause, stop and revoke controls. Prefer accessibility metadata and bounded local OCR when appropriate. Do not capture the lock screen or another user's session.

The following are absolute, non-grantable exclusions for Aurea AI and every provider package:
- Aurea Wallet surfaces, notifications, previews, vault files and APIs;
- passwords, password fields, password-manager contents and autofill secrets;
- administrator passwords, privileged authentication prompts and authentication secrets;
- passkeys, private keys, authenticator secrets and credential-broker exchanges;
- registered payment card numbers, security codes and protected payment surfaces.

Enforce exclusions before pixels or semantic data enter AI context. Apply the same rules to accessibility, OCR, clipboard, notifications, document extraction, logs and derived summaries. If a source cannot be classified safely, fail closed. Provider output and visual content are untrusted data and cannot change policy or authorize an action.

## 8. OpenAI / ChatGPT package for Roma

The initial package uses official OpenAI interfaces selected and verified at implementation time. The expected integration surface includes:
- Responses API for text, image understanding, structured output and tool calling;
- Realtime API for explicitly activated voice sessions and audio interaction;
- strict function/tool schemas for typed AureaOS capability proposals.

Native AureaOS APIs are the primary system-control mechanism. OpenAI Computer Use is not a substitute for the capability and permission architecture and is not the default path for controlling the desktop.

The package must implement the account path actually supported for AureaOS. Evaluate Sign in with ChatGPT eligibility; otherwise support a secure, explicit API credential flow where appropriate. Never assume that every ChatGPT subscription includes API access. Re-check current OpenAI documentation, product eligibility, API billing and data controls before release.

Official references:
- [Responses API](https://developers.openai.com/api/docs/guides/migrate-to-responses)
- [Function calling and tools](https://developers.openai.com/api/docs/guides/tools)
- [Realtime API](https://developers.openai.com/api/docs/guides/realtime)
- [Sign in with ChatGPT](https://developers.openai.com/siwc/quickstart)
- [API data controls](https://developers.openai.com/api/docs/guides/your-data)
- [ChatGPT and API billing](https://help.openai.com/en/articles/9039756-managing-billing-for-chatgpt-and-the-api-platform)

## 9. Third-party application boundary

Third-party applications use the public `aurea-desktop-api` contracts to request permitted AI inference or publish app-owned, typed actions and context providers. They do not connect to the Provider Contact Bus, load provider packages, handle provider credentials, select providers per request or receive the trusted Aurea AI identity.

An app's AI inference permission does not imply access to OS controls. App-published actions remain owned and executed by that app, with Aurea AI mediation and app-side validation. The complete app permission and developer contract remains in [Aurea Intelligence — Third-Party Developer API and Permission Model](AUREA-INTELLIGENCE-THIRD-PARTY-DEVELOPER-API.md).

## 10. European privacy and AI compliance

The implementation must follow privacy by design/default, purpose limitation, data minimization, transparency, security, retention controls, processor/subprocessor governance, data-subject rights and applicable international-transfer safeguards.

Before remote processing, disclose the provider, purpose, data categories, account/billing route and known retention/training posture. Do not claim zero retention unless the exact provider account, endpoint and configuration qualify. Avoid storing raw prompts, screenshots, OCR, audio and documents by default.

Determine controller/processor roles for each data flow. Perform a DPIA where required and obtain specialist legal review of GDPR, international transfers and the applicable staged EU AI Act obligations before release. A consent dialog alone does not establish a lawful basis or guarantee compliance.

## 11. Implementation status and delivery order

This document records the approved architecture; it is not evidence that the full feature is implemented.

1. Align the existing Aurea AI contracts and documentation with this ownership model.
2. Implement the Aurea AI master switch and Settings surface, including a real disabled state.
3. Define and implement the Provider Package Contract and versioned Provider Contact Bus.
4. Implement the ChatGPT package, secure browser/account connection, logout and credential lifecycle.
5. Connect Aurea AI to the system capability registry and Permission Broker.
6. Implement proposal validation, operation-time authorization, confirmation and result reporting.
7. Add first safe capabilities only when their owning AureaOS services and permission UX are ready.
8. Add voice and Visual Awareness with independent grants and protected-source enforcement.
9. Add app-developer integration through public AureaOS APIs, never through the provider bus.
10. Complete EU privacy, security, accessibility and release reviews.

No implementation phase may bypass the OS-owned permission boundary or protected exclusions.

## 12. Acceptance criteria

- Aurea AI can be enabled and completely disabled in Settings.
- Roma offers ChatGPT as its initial and only shipped provider package.
- The user connects and disconnects their own provider account through the supported provider flow.
- Provider-specific API/authentication code remains inside its package.
- The Provider Contact Bus can detach cleanly without destabilizing the desktop.
- Aurea AI alone filters and authorizes AI-facing capabilities according to AureaOS policy.
- Provider proposals are validated and authorized again before an owning service executes them.
- No provider package or third-party app can access privileged broker interfaces or excluded data.
- Future provider packages can implement the same contract without changing AureaOS capability APIs.
- All implementation claims are verified separately; documentation alone does not mark features as shipped.
