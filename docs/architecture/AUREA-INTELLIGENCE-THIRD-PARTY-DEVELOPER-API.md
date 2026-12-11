<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Intelligence — Third-Party Developer API and Permission Model

- Status: approved application API architecture; implementation contract, not a released SDK or running service. Roma's only provider is OpenAI/ChatGPT.
- Target: AureaOS Roma, Fedora Linux 45.
- Canonical public contract crate: `aurea-desktop-api`.
- Trusted host boundary: `aurea-intelligence-host`.
- Legal baseline reviewed: EU GDPR (Regulation (EU) 2016/679) and AI Act (Regulation (EU) 2024/1689), current as of 11 December 2026. This is an engineering design, not legal advice.

## 1. Decision\n\nFor AureaOS Roma, OpenAI/ChatGPT is the only supported AI provider. Aurea Intelligence remains the system-owned capability and security layer, not a model. Its internal provider bridge is replaceable, but application APIs never expose provider selection. See [AureaOS Roma — ChatGPT Integration and Capability Bus](AUREAOS-ROMA-CHATGPT-INTEGRATION-AND-CAPABILITY-BUS.md).

Aurea Intelligence is a system capability available to authorized first-party and third-party applications through documented, versioned AureaOS APIs.

**Applications may use Aurea Intelligence; they never become Aurea Intelligence.** A third-party application receives only the public client interface and the specific results or app-owned actions that the user authorized. It never receives the trusted host identity, provider credentials, privileged broker socket, unrestricted screen/microphone access, or the host's system-control authority.

Adopt a two-sided integration model inspired by the documented strengths of macOS App Sandbox/TCC and App Intents, and Windows package capability declarations, privacy-sensitive capability controls and restricted capabilities:

1. **AI client API — application to Aurea Intelligence.** An app may request model inference, summarization, translation, rewriting, structured extraction or other published AI tasks. It supplies only data it owns or data explicitly selected/authorized by the user.
2. **App action/context API — Aurea Intelligence to application.** An app may publish typed actions and user-authorized data providers. Aurea Intelligence can discover and propose those actions in a system experience, but the application executes its own action in its own process and under its own permissions.

These are separate contracts and permission paths. A request to use AI does not grant the AI access to the app's private data; publishing an app action does not grant the app access to operating-system controls.

## 2. What the platform research establishes

### macOS

- App Sandbox uses kernel-enforced restrictions and explicit entitlements to limit filesystem, network and hardware access. Entitlements express the app's declared need; for protected resources, user authorization is still required in many cases. <https://developer.apple.com/documentation/security/app-sandbox>
- macOS protected-resource prompts are app-specific and explain the purpose of access. The user can later change authorization in system settings. Camera and microphone authorization are explicit and remembered per app. <https://developer.apple.com/documentation/bundleresources/protected-resources> <https://developer.apple.com/documentation/bundleresources/requesting-authorization-for-media-capture-on-macos>
- App Sandbox file access is narrow by default; user-selected documents and security-scoped access provide controlled extensions rather than blanket home-folder access. <https://developer.apple.com/documentation/security/accessing-files-from-the-macos-app-sandbox>
- App Intents makes app-defined actions and entities available to system experiences such as Apple Intelligence, Siri, Spotlight and Shortcuts. The app describes structured actions; it does not hand the assistant unrestricted execution of its internals. <https://developer.apple.com/documentation/appintents>

### Windows 11

- Packaged apps declare capabilities in their package manifest to access resources such as libraries, camera and microphone. Microsoft advises declaring only capabilities actually needed, and exposes privacy-sensitive capabilities in Windows privacy settings so users can dynamically control them. <https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/app-capability-declarations>
- Windows distinguishes general, device, restricted and custom capabilities. Restricted capabilities require additional justification and approval for Microsoft Store distribution; some are intended only for Microsoft or selected partners. <https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/app-capability-declarations>
- The model is not identical for every Windows desktop app: package identity and AppContainer status affect which declarations and restrictions apply. A packaged desktop app running at medium integrity is not automatically equivalent to an AppContainer app. The manifest alone must not be mistaken for a universal sandbox. <https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/app-capability-declarations>

### AureaOS interpretation

Reuse the common principles, not the proprietary implementation details:

- declare intent before use;
- identify the installed app through OS-controlled identity, not a self-asserted package name;
- separate declaration, user consent, policy approval and runtime authorization;
- mediate protected resources at the owning system service;
- make grants visible, revocable and scoped;
- expose structured app actions and data contracts instead of arbitrary automation;
- retain a distinct restricted-capability path for genuinely privileged operations.

AureaOS must not copy either platform's assumptions about package trust, signing infrastructure or sandbox level. Our enforcement must be native to Linux: service identity, private D-Bus policy, kernel peer credentials, SELinux domains, systemd lifecycle and service-side authorization.

## 3. The two integration directions

### 3.1 Applications consuming AI

Examples:
- a notes app asks Aurea Intelligence to summarize a note selected by the user;
- a mail app asks for a draft rewrite and sends only the selected message body;
- a photo app asks for a caption for a user-selected image;
- a terminal requests an explanation of selected command output, not the entire PTY stream;
- an accessibility app requests a description of a user-selected region under the screen-context policy.

The application calls the Aurea Intelligence client API. In Roma, the Host routes requests only to ChatGPT through its private detachable provider bridge. The application cannot choose a provider or receive OpenAI credentials. Account configuration, quotas, remote disclosure, retention policy and cancellation remain system-owned.

An app may use AI without requesting any system-control capability. The AI request permission is not a shortcut to screen, microphone, filesystem, clipboard, credentials or desktop control.

### 3.2 Aurea Intelligence consuming app-provided actions and context

Applications may optionally register:
- **Actions:** typed operations such as `create_note`, `search_mail`, `add_calendar_event`, or `play_selected_album`.
- **Entities:** stable, app-owned records such as a note, message, event or media item.
- **Context providers:** narrowly scoped queries that return only records or fields the user authorized.

The app publishes a versioned schema: action ID, human-readable purpose, input schema, output schema, target entity types, required app capabilities, risk class, confirmation policy, timeout, cancellation behavior and whether an undo operation exists.

Aurea Intelligence can discover and propose an action. The app validates all arguments and authorization again when executing it. Model output is untrusted input. It cannot create new action IDs, expand schemas, change permissions, or silently invoke a high-impact action.

The app remains responsible for its own data and operation. If the app is unavailable, the action fails clearly; the system must not emulate it through shell commands, UI scraping or private database access.

## 4. Public API shape

Keep `aurea-desktop-api` as the sole public contract crate. Extend its existing `ai` module with application-facing request and action contracts; do not move trusted host identity into the public SDK.

The public client surface should be conceptually equivalent to:

- `AiClient::submit(request)` — submit a bounded, typed inference request.
- `AiClient::subscribe(request_id)` — receive bounded request-scoped events and output chunks.
- `AiRequest` — request ID, task, user-visible purpose, input references, deadline and output constraints. Provider selection is deliberately absent from the app request: the Host owns the active ChatGPT connection.
- `AiInput` — explicit typed payload or system-mediated selection reference; never an ambient filesystem path or arbitrary process handle. A selection ID is only a lookup reference and must be validated against trusted broker state.
- `AiEvent` — accepted, consent-required, streaming output, completed, cancelled or typed failure.
- `AiClient::cancel(request_id)` — cancel pending work.
- `AiApplicationDeclaration` — declare supported AI tasks, app-owned actions and context providers in the application manifest.
- `AiActionDescriptor` — publish a versioned action schema, risk class and confirmation behavior.
- `AiEntityDescriptor` and `AiContextProviderDescriptor` — describe bounded app-owned entities and context fields without exposing private storage.
- `AiContextProvider` — app callback/service contract for a bounded, user-authorized context query.

The current Rust `ai` module now defines `AiClient` with request-scoped event streams and cancellation, bounded `AiRequest`/`AiInput` (including opaque references to OS-selected audio/image resources), typed `AiEvent` and errors, `AiApplicationDeclaration`, versioned `AiActionDescriptor` with risk classification, schema-checked `AiActionProposal`, bounded entity/context-provider descriptors and the app-owned `AiActionProvider`/`AiContextProvider` contracts. Media selection references are not authorization tokens: the system must resolve them against trusted portal state and enforce media-size limits before reading. These are technology-independent contracts only; no public AI request transport or integrated host runtime is claimed. Context-provider transport and entity query contracts remain a later implementation block.

The public SDK must not contain:
- `AuthenticatedAureaIntelligenceHost` or any constructor/resolver for it;
- provider API keys, refresh tokens or credential handles;
- broker sockets, privileged D-Bus names or service file descriptors;
- arbitrary shell execution or generic "run this command" APIs;
- raw screen, microphone, camera, Wallet or credential access.

The dedicated `aurea-intelligence-host` crate owns the trusted host identity boundary. Concrete Linux verification and privileged IPC remain separate implementation work.

## 5. Application identity and declaration

Extend the existing application manifest model with optional, versioned AI integration metadata. Do not treat metadata as a permission grant.

An app manifest may declare:
- AI client tasks it intends to use (for example text generation, summarization, translation, transcription);
- app actions it publishes;
- entity/context-provider schemas;
- a concise, localized purpose string for each sensitive data flow;
- the app's data categories and maximum payload sizes.

The manifest validator checks identifiers, schema versions, duplicate IDs, size limits and exact consistency between AI task/action declarations and `AiInference`/`AiActionProvider` capability declarations. `AiRemoteProcessing` additionally requires `AiInference`. Installer-side package signature binding and approval workflows remain future work. The system shows users what an app requests and why. A manifest update that adds a sensitive capability or materially changes a purpose requires renewed review/consent.

Package identity must be derived from trusted installation metadata and bound to the actual running process. A manifest is a declaration, not proof of process identity. For untrusted or unpackaged apps, use a clearly weaker, explicitly labelled trust class and do not silently grant capabilities that require verified package ownership.

## 6. Permission model: four distinct gates

Never collapse these concepts:

1. **Declaration:** what the app says it needs.
2. **Platform policy:** whether this app class may request this capability at all.
3. **User authorization:** whether the user approves this purpose and scope.
4. **Operation-time enforcement:** whether the current caller, session, target, grant and policy still authorize this exact operation.

A grant is bound to the authenticated application ID, process/session context where appropriate, capability, purpose, target/resource scope, allowed operations, expiry and revocation generation. Re-check it at the receiving service for every protected operation. A cached grant object in the app is never proof of current authorization.

Suggested grant lifetimes:
- one-shot for a single selected item or action;
- session for an active workflow such as dictation or screen awareness;
- persistent only for narrowly defined, low-risk recurring access, visible in Settings and revocable at any time.

Do not provide wildcard grants such as `all files`, `all screens`, `all system settings` or `all AI actions`.

### Permission tiers

| Tier | Examples | Default treatment |
|---|---|---|
| Ordinary | AI on text supplied directly by the app; app-owned structured action discovery | App identity and policy check; disclose AI processing; no unrelated OS resource grant implied |
| User-selected data | One file, selected text, chosen image, selected window/region | System picker/selection; explicit scoped grant; disclose remote destination before upload |
| Sensitive session | Microphone, camera, continuous screen awareness, notifications, broad personal-data sources | Dedicated system consent, clear purpose and visible active indicator; session scope; immediate stop/revoke |
| Restricted system authority | OS settings/control plane, device administration, other apps' data, credentials, Wallet, passkeys, private keys | Not available to ordinary third-party apps through AI. Specific narrow system APIs may be granted separately under their own policy; credential/Wallet exclusions are absolute for AI. |

The AI service itself must not be a privilege escalation proxy. A third-party app may ask Aurea Intelligence to perform inference on its authorized input, but it cannot ask the host to use the host's own screen, microphone or system-control grants on the app's behalf.

## 7. AI actions and user confirmation

Use a risk-aware action policy:

- **Read-only, app-owned, user-selected:** may execute after the initiating user action and relevant data grant; show source and destination.
- **Reversible, low-impact changes:** preview first; confirmation may be configurable only for a trusted, narrowly scoped workflow.
- **External side effects or communication:** require a clear confirmation showing the recipient, content and consequence (send email/message, publish, share).
- **Financial, legal, identity, security or destructive operations:** never execute solely from model output; require explicit user interaction in the owning app/system flow and, where appropriate, fresh authentication.
- **OS control:** only through the System Control Plane and its own per-capability policy. Third-party app cannot inherit Aurea Intelligence's system authority.
- **Wallet, passwords, administrator credentials, passkeys, private keys and payment-card secrets:** no AI action, provider or context API.

An action descriptor is not a capability grant. The application must validate user intent and arguments at execution time. High-impact actions need a human-readable preview and a confirmation bound to the exact action parameters; changing parameters invalidates confirmation.

## 8. Data-flow privacy and EU requirements

This design must support compliance with EU law, but software architecture alone cannot certify an organisation's legal compliance. Roles and legal bases depend on the actual service, provider contracts, purposes and deployment.

### GDPR (Regulation (EU) 2016/679)

Build for these requirements from the start:

- **Articles 5 and 25:** lawful, fair and transparent processing; specified purposes; data minimisation; storage limitation; privacy by design and by default. Default to local processing where feasible, selected input only, no silent background collection, short retention and no raw-content audit logs. <https://eur-lex.europa.eu/eli/reg/2016/679/oj/eng/>
- **Articles 24 and 32:** accountable technical/organisational measures and security appropriate to risk, including confidentiality, integrity, resilience and regular assessment. Use encryption, access isolation, bounded processing and incident-ready controls.
- **Article 28:** when a provider acts as processor, appropriate processor terms and subprocessor controls are needed. Do not assume every AI provider is automatically a processor; determine roles from the actual purposes and means of processing.
- **Article 35:** perform a DPIA before processing likely to create high risk. Screen-awareness across multiple monitors, systematic observation, special-category data or consequential profiling require careful DPIA screening; a DPIA is not automatically mandatory for every local AI request.
- **International transfers:** if personal data are sent outside the EEA, the controller must assess the applicable GDPR Chapter V transfer mechanism and safeguards. Provider choice must disclose processing location and relevant transfer information where known.

A system permission prompt is a technical authorization mechanism, not by itself the GDPR legal basis for every processing operation. Likewise, a user's consent to send one selected document to an AI provider does not automatically settle the legal basis, transparency, retention or controller/processor obligations for every party.

The EDPB Opinion 28/2024 is relevant to AI model deployment: claims of anonymisation and reliance on legitimate interest require case-specific assessment; legitimate interest requires a lawful, clearly articulated, real interest, necessity and balancing against data-subject rights. <https://www.edpb.europa.eu/documents/opinion-of-the-board-art-64/opinion-282024-on-certain-data-protection-aspects-related-to_en>

### EU AI Act (Regulation (EU) 2024/1689)

- Determine the role of each actor per deployment: AureaOS may be provider of an AI system or platform component in one context; an application developer or organisation may be provider/deployer in another. Provider, deployer and model-provider roles must not be conflated.
- Apply AI literacy measures appropriate to staff and other people operating or using AI systems on an organisation's behalf (Article 4).
- For systems intended to interact directly with people, design clear disclosure that the person is interacting with AI where the Article 50 conditions apply.
- Where AI generates synthetic audio, image, video or text, assess the applicable machine-readable marking/detection duties and their exceptions under Article 50. Do not assume every ordinary text transformation has identical obligations.
- Classify each intended use against the AI Act's prohibited-practice and high-risk rules. A general desktop assistant is not automatically high-risk merely because it uses an AI model; specific intended purposes and use contexts determine classification.
- As of 11 December 2026, the AI Act's general application date of 2 August 2026 has passed, while specific provisions have staggered application dates. High-risk Annex III rules are scheduled for 2 December 2027 and high-risk AI embedded in regulated products for 2 August 2028 under the current consolidated text. Track amendments and Commission guidance before each release.

Official text and application schedule: <https://eur-lex.europa.eu/eli/reg/2024/1689/oj/ita>

## 9. Provider neutrality and user choice

Third-party apps call Aurea Intelligence, not ChatGPT/Gemini/Claude SDKs directly through the platform API.

Aurea Settings owns provider connection and account status. The host chooses the configured provider according to user preference and capability compatibility. It must disclose:
- provider and model where known;
- local or remote processing;
- data categories and approximate payload;
- provider retention/training policy where contractually and technically established;
- processing region and transfer information where known;
- costs, quotas and subscription/API entitlement differences.

Never claim that a consumer subscription includes API access. Never put shared provider credentials in an app package, app process, environment variable or public API response.

Apps may independently integrate an external AI service outside Aurea Intelligence, subject to their own policies and legal obligations. Such traffic is not an Aurea Intelligence request and must not be presented as protected by AureaOS's central AI permission model.

## 10. Developer experience

The future developer kit should provide:
- Rust client crate first, generated or documented language-neutral D-Bus contract for other languages;
- manifest/schema tooling and local validation;
- example app for a note summarizer and an app exposing a typed action;
- permission simulator and denial/revocation examples;
- stable error taxonomy for unavailable provider, missing grant, expired grant, user cancellation, policy denial, rate limit, timeout and unsupported modality;
- compatibility/version negotiation and documented deprecation policy;
- test service/mock provider that never needs real provider credentials;
- Store review metadata for sensitive capabilities and AI data flows.

Do not release an SDK as stable until service identity, D-Bus authorization, user consent UI, grant storage/revocation, provider isolation and service-side operation checks exist.

## 11. Implementation sequence

1. Finalize public AI client/action/context contracts in `aurea-desktop-api`, separate from trusted host identity.
2. Extend application manifest and installer validation with optional AI declarations and schema versions.
3. Define D-Bus interfaces for AI client requests and app action registration; keep the privileged host-to-system broker on a separate protected interface.
4. Implement app identity resolution and permission broker integration; declaration never equals authorization.
5. Implement consent/revocation UI and per-operation enforcement.
6. Implement bounded provider-neutral inference and provider isolation.
7. Add app action discovery, previews, confirmation and app-owned execution.
8. Add privacy disclosure, data-flow records, retention controls, DPIA support material and AI Act transparency/classification documentation.
9. Publish SDK, sample applications and developer guidance only after the security boundary is operationally verified.

## 12. Non-negotiable invariants

- Public app API and privileged host API remain separate.
- No application or provider can mint a trusted Aurea Intelligence host identity.
- No provider receives OS control authority or raw credential material.
- No app receives ambient screen, microphone, camera, clipboard or filesystem access by asking AI.
- No model output is executable authority.
- No action can expand its own declared schema or permissions.
- Every protected operation is checked at the receiving service and can be revoked.
- Wallet, passwords, admin credentials, passkeys, private keys and payment-card secrets are outside AI access.
- Local/offline system functions continue when providers are unavailable.
- The system clearly tells the user what data leaves the device, to whom, for what purpose and under what configured retention/transfer conditions.
