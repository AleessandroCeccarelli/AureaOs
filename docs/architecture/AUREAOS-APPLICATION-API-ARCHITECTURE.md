<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Application API Architecture

- Status: approved architecture direction; public contract foundations are being implemented.
- Platform: AureaOS Roma 1.0 on Fedora Linux 45, x86_64.
- API source of truth: `Aurea-APIs/aurea-desktop-api`.
- First-party desktop implementation and AureaOS-owned production services: native Rust. The platform core must not embed another-language interpreters or foreign-language runtime bridges.
- Application transport: D-Bus session bus selected as the desktop IPC transport; service implementations and identity binding remain unimplemented.
- Permission broker: typed orchestration, deny-by-default policy, trusted identity-resolution contract and process-local development grant repository implemented; production D-Bus adapters, consent UI, policy loading and durable grant storage remain unimplemented.
- Public SDK packaging and compatibility guarantees: not yet released.

## 1. Purpose

AureaOS is one integrated desktop platform. The shell, first-party applications, system tools and independently developed applications share the same system experiences through documented AureaOS APIs.

An application should not create a competing notification center, appearance service, credential store, window policy or device-permission model when AureaOS provides the corresponding system capability.

The platform API is the intended boundary between applications and desktop services. The current crate is an evolving internal contract foundation; it is not yet a released external SDK. AureaOS-owned production components and first-party applications are implemented natively in Rust; the platform does not embed interpreters or foreign-language bridges. Independent third-party applications may use their own implementation language, but integrate through documented, versioned service protocols and permission checks. They never access service storage directly.

## 2. Shared experience ownership

| Experience | Platform owner | Application integration |
|---|---|---|
| Appearance, themes and accessibility | Aurea Appearance / Human Interfaces | Read system preferences and use semantic tokens and accessible controls |
| Application menu structure and shared commands | Aurea Human Interfaces; exposed through Aurea Desktop API contracts where runtime integration is needed | Use the canonical menu model, shared command IDs, labels, ordering, shortcut metadata and application-specific extension rules |
| Notifications and history | Aurea Notifications | Submit notifications and actions through the system service |
| Window state, workspaces and tiling | Aurea Shell / Window Manager | Use supported requests and state notifications |
| Passkeys and credentials | Aurea Credential Broker (planned) | Request mediated authentication; never access raw credential storage |
| Files and user-selected resources | Aurea file portals (planned) | Request scoped access; do not bypass user consent |
| Audio, camera and screen capture | Aurea device/portal services (planned) | Request explicit capabilities and use approved media interfaces |
| Network connectivity | Fedora NetworkManager, presented by Aurea Settings | Use supported connectivity operations; do not manage interfaces directly |
| Search and application discovery | Quaero (planned) | Register searchable metadata through the approved index contract |
| Spelling, dictionary and text assistance | Aurea Language Services (planned) | Use shared spelling, suggestions, dictionary lookup and language-aware text APIs; applications do not bundle competing dictionaries |
| AI assistance and provider access | Aurea Intelligence (planned) | Use the shared provider-neutral AI API; provider accounts are configured once per user, not once per application |
| Installation and updates | Aurea Store / Aurea Update (planned) | Use the system installation/update workflow |

This table defines ownership and intended integration. It does not claim that every provider or service is implemented.

## 3. Layer boundaries

1. **Fedora platform:** kernel, drivers, systemd, D-Bus, NetworkManager, PipeWire, portals and maintained system libraries.
2. **AureaOS system services:** policy, permission decisions, service lifecycle and adapters to Fedora infrastructure.
3. **Aurea Desktop API:** technology-independent public data types and service contracts. It must not depend on the compositor, renderer or a particular GUI toolkit.
4. **Aurea Shell and compositor:** desktop presentation, window policy, Wayland protocol handling and rendering.
5. **Aurea Human Interfaces:** shared visual tokens, accessible interaction patterns and reusable UI components.
6. **Applications:** product-specific workflows. Applications consume platform APIs; they do not embed private copies of system services.

The existing `aurea-desktop-api` crate already contains internal contracts used between desktop components. Its new `application` module establishes the first application-facing metadata and capability vocabulary. It is not yet a released external SDK.

## 4. Public contract rules

- Every application identifies itself with a stable application ID.
- Every application manifest declares the AureaOS API major/minor version it targets.
- Applications declare only the capabilities they need.
- Declaring a capability is not permission to use it.
- A trusted broker authenticates the application, obtains consent where required and checks every privileged IPC operation.
- The system, not the application, owns identity, permission decisions, notification source identity, timestamps and security-sensitive metadata.
- Service contracts are independent of their transport. D-Bus, Wayland protocols or another IPC mechanism require a separate architecture decision.
- Breaking API changes require a major version; compatible additions use a minor version.
- Unknown required capabilities must fail closed.
- APIs expose user intent and safe operations, not raw access to privileged system internals.

## 4.1 Shared application menu contract

All first-party applications consume one AureaOS menu convention owned by Human Interfaces. The canonical menu bar always contains File, Edit, View, Navigate, Window and Help in that order. Localized labels may change, but ordering, shared command identity, command placement and relative ordering do not.

Shared commands use stable semantic command identifiers rather than application-specific labels or callback conventions. Their menu placement, localized label key, icon meaning, shortcut metadata, enabled/disabled state and invocation contract are defined once and reused by applications. The same command must not appear under different top-level menus in different applications.

Applications may append product-specific commands inside a canonical menu after its shared commands. A dedicated application-specific top-level menu is permitted only for a substantial, distinct workflow; it is inserted after View and before Navigate. Aurea Terminal's Tabs menu is the reference example. This extension must not reorder or replace the six canonical menus.

The API contract describes command identity and metadata; Human Interfaces owns presentation, localization, ordering, spacing and interaction behavior. Applications provide capability-checked actions and state, not private copies of the shared menu system. Menu visibility or disabled state is not an authorization boundary: the service must still authenticate and authorize every protected operation.

The detailed visual and command conformance rules live in [AureaOS Application Design Guidelines](../../aurea-human-interfaces/APP-DESIGN-GUIDELINES.md). Do not implement a competing menu convention in an application.
 
## 5. Application manifest foundation

Privileged Aurea Intelligence host identity is intentionally excluded from this public SDK and is owned by the separate `aurea-intelligence-host` crate. Ordinary applications must never receive or construct its authenticated host context.

The Rust `aurea_desktop_api::application` module defines:

- `ApplicationId`: validated stable identifier.
- `ApiVersion`: major/minor API version.
- `ApplicationCapability`: declared system capabilities.
- `PermissionScope` and `PermissionGrant`: permission vocabulary.
- `ApplicationManifest`: identity, display name, application version, API version, optional summary and declared capabilities.
- `ManifestError`: explicit validation failures.\n- `CapabilityRequest`, `PermissionDecision`, `PermissionGrantRecord` and `PermissionBroker`: bounded permission requests, explicit consent outcomes, grant metadata and broker operations.\n- `AuthenticatedApplication`: opaque caller context with crate-restricted construction; only a verified transport adapter may create it, and it carries capabilities from trusted installed-manifest metadata.
- `CapabilityPolicy`: deny-by-default rule evaluator that denies undeclared capabilities, requires consent by default and never auto-approves persistent requests.
- `GrantRepository`: storage adapter boundary with application-scoped lookup, store, revocation and active-grant checks; session grants carry an explicit session binding. `InMemoryGrantRepository` is a process-local development adapter only; it is neither durable nor suitable as the production store.
- `PermissionBrokerService`: orchestration of policy evaluation, active-grant reuse, explicit consent, grant creation, listing and revocation through injected trusted adapters. It also exposes an operation-time check that re-evaluates current policy and authoritative grant state; callers must use it at each protected service boundary.
- `AuthorizedNotificationProvider`: authenticated notification entry point that checks the caller's current `notifications` grant before publishing or dismissing, then delegates to the notification backend. The backend must still enforce notification ownership and rate limits.
- `AuthorizedWindowManagementProvider`: authenticated window-management entry point that checks the current `window-management` grant before delegating commands. This wrapper alone does not bind a target window to the caller. The public API `WindowId` is an opaque string, while `aurea-windowing::WindowId` is a numeric identity, and `WindowRecord` currently has no authenticated owner field. Do not parse or cast between these identifiers and do not trust a client-supplied owner. The production compositor adapter must own a registry mapping live Wayland surface/client resources to Windowing IDs and authenticated process/application identity; it must resolve the public opaque ID through that trusted registry and enforce ownership, lifecycle, focus and workspace policy before mutating Windowing state. Until that registry and adapter exist, application-facing window-management integration is structurally incomplete.
- `AuthorizedCaptureProvider`: checks current screen-capture authorization and independently checks system-audio and microphone capabilities for recording requests. Combined audio recording requires both grants. It returns the capture core's permission value; source acquisition and revocation-driven shutdown remain the responsibility of the trusted capture service. The `revalidate_session_for` operation re-checks grants during capture, transitions the capture coordinator to `Revoked` on denial or broker failure, and synchronously delegates source shutdown through `CaptureSourceController`; a concrete compositor/PipeWire controller and active worker integration remain outstanding.
- `AuthenticatedCallerResolver`: transport-neutral contract helper for resolving a unique D-Bus message sender through bus-provided UID/PID credentials and trusted installed-application metadata. It is not, by itself, a Linux process-instance pinning boundary. Production Linux services must use `LinuxSessionBusCallerResolver`, which pins the exact process with pidfd/start-time evidence, resolves logind session ownership and installed-app provenance, re-queries the unique sender, and checks the pinned process before returning the authenticated context. The generic helper is suitable only when its injected resolver independently provides equivalent process-lifetime and attribution guarantees.
- Session lifecycle: the broker exposes an authenticated session-end operation that removes only that application's session-scoped grants and preserves persistent grants.

The manifest is metadata, not an authorization token. A trusted installer/launcher and permission broker must independently authenticate the installed application and enforce policy.

Example contract shape (illustrative only; no installer currently consumes this format):

```toml
[application]
id = "it.aureaos.example"
name = "Example"
version = "1.0.0"
api-major = 1
api-minor = 0
summary = "An example AureaOS application"

[permissions]
request = ["notifications", "appearance-read"]
```

The current Rust type is the source contract for the first implementation. A canonical on-disk schema and parser/installer integration remain future work.

## 6. Permission and security model

The user-facing home for permission inspection, consent history and revocation is the single **System Settings → Privacy & Security** category. The modular provider architecture, device permissions and system-wide policy direction are specified in [AureaOS Privacy & Security — Unified Access Control Architecture](AUREAOS-PRIVACY-SECURITY-ACCESS-CONTROL.md). The existing application PermissionBroker remains the application-grant foundation and must be integrated into that center rather than replaced by a parallel app-permission implementation.


- Default deny: no capability is granted merely because it appears in a manifest.
- Least privilege: applications request the narrowest operation and resource scope.
- User mediation: sensitive capabilities require a clear AureaOS-owned consent surface.
- Revocation: users must be able to inspect and revoke persistent grants in Aurea Settings.
- Session scope: transient access expires at logout or session end.
- Identity binding: the broker binds requests to the authenticated application identity, not a caller-supplied string.
- Auditability: security-relevant grants, denials and revocations are recorded without logging secret material.
- Credentials: passkeys are mediated through a credential broker and standards-based authentication flow; applications never receive private keys or unrestricted credential database access.
- File/device access: use scoped portals and established Fedora interfaces rather than broad filesystem or device access.

## 7.1 Shared language services (planned)

AureaOS provides one system language service through `aurea-desktop-api`. First-party and authorized third-party applications use the same contracts instead of embedding separate spellcheckers or shipping duplicate dictionaries.

The initial language-service contract covers the seven currently supported UI locales: Italian (`it-IT`), English (United States, `en-US`), English (United Kingdom, `en-GB`), German (`de-DE`), French (`fr-FR`), Spanish (`es-ES`) and Portuguese (Brazil, `pt-BR`). UI locale and text language remain distinct: an application may ask to check a passage in a language different from the system UI language.

The service is designed to expose independent operations for word lookup/definitions, spelling checks, replacement suggestions, user-dictionary additions and removals, and language detection where reliable. Grammar/style suggestions may be added as a separately identified capability; they must not be presented as deterministic spelling results. Apps can request a specific locale or ask for the user's preferred writing language. Unknown or unavailable dictionaries return a typed unavailable-language result rather than silently pretending to check the text.

Dictionary and spelling data should be local-first, versioned and updateable independently of applications. Personal words belong to the user's profile and are shared across applications subject to privacy settings. Applications receive results, not direct access to private dictionary files. Dictionary licensing, backend selection, morphology/grammar engines, packaging and user-dictionary synchronization require explicit review before implementation. No particular dictionary corpus or engine is selected by this contract.

The service must support bounded requests, cancellation, locale-aware results and operation-time authorization where personal data or settings are modified. It must not send typed text to a remote AI provider for ordinary spellchecking. AI-assisted rewriting or explanation is a separate, explicit Aurea Intelligence operation.

## 7.2 Service contract design

System service APIs should follow a common pattern: typed and bounded requests, typed responses, stable errors, event subscriptions for state changes, authenticated caller identity, authorization at the service boundary, and explicit cancellation and resource cleanup.

A service provider implementation is private to the service or adapter. Applications must not depend on compositor internals or private Rust structs to use the service.

## 8. Compatibility and lifecycle

- API major versions identify compatibility boundaries.
- A service may add optional fields or capabilities in a minor release.
- Removing or changing the meaning of a published field requires a major version or a documented migration period.
- Deprecated APIs remain available for a documented transition period when practical.
- The platform publishes a supported API version and compatibility policy before declaring an external SDK stable.
- First-party applications are API consumers too; they must not receive privileged undocumented shortcuts unavailable to third-party applications.

## 9. Development sequence

1. Establish versioned Rust contract types and manifest validation.
2. Document capability ownership and permission semantics.
3. Define service-by-service typed request/response/event contracts.
4. Implement D-Bus service interfaces and authenticated caller identity binding.
5. Implement the permission broker and service registry.
6. Add first-party applications as API consumers.
7. Publish SDK packaging, examples, compatibility guarantees and developer documentation.
8. Add conformance tests and an application compatibility review process.

The selected transport and method contracts are specified in [AureaOS D-Bus Service Interfaces](AUREAOS-DBUS-SERVICE-INTERFACES.md). That document is an implementation specification, not evidence that the services are already running.

## 10. Current implementation status

Implemented:
- application API version type and current version constant;
- shared menu command identities, structured context-menu models, and bounded application context-menu request/invocation contracts bound to an authenticated application identity (type-level only);
- proposed D-Bus context-menu presentation, dismissal and unicast command-reply protocol with authenticated request ownership (specification only);
- stable application ID validation;
- capability and permission vocabulary;
- serializable application manifest contract and validation;
- typed notification-center, Do Not Disturb, window-management and mediated passkey/WebAuthn contracts;\n- typed permission broker boundary, bounded capability requests, consent decisions, grant records and opaque authenticated caller context;
- storage-independent policy evaluator with deny-by-default behavior, trusted-manifest declaration checks and persistent-grant consent enforcement;
- D-Bus session bus selected as the IPC transport, with interface mapping documented.

Not implemented:
- external SDK release or language bindings;
- shared dictionary/spellcheck service implementation, dictionary data packages, personal dictionary storage and app integrations;
- on-disk manifest parser or installer integration;
- D-Bus service implementation and authenticated application identity at runtime;
- context-menu D-Bus service, opaque request-token generation, unique-sender unicast delivery, compositor presentation adapter and application SDK binding;
- permission broker implementation, trusted runtime identity resolver, grant persistence or revocation UI;
- administrator policy loading and policy migration; operation-time permission-check adapters for notifications, window management and capture exist; capture now has a revocation transition and source-shutdown hook, but concrete D-Bus integration and a runtime capture source controller remain outstanding;
- wiring the session-end hook to the real logind/systemd user-session lifecycle;
- durable grant repository implementation, encryption/backup policy and session lifecycle integration;
- concrete consent UI, secure clock/ID adapters, D-Bus service bootstrap and OS-backed credential/application metadata adapters;
- concrete external application service providers;
- conformance test suite.

Do not describe the application ecosystem as ready for third-party production applications until transport, authorization, service implementations and compatibility policy are complete.


## Aurea Intelligence privileged host identity

The shared API now defines an opaque `AuthenticatedAureaIntelligenceHost` context in `ai_security`. External applications cannot construct or deserialize it. A future trusted IPC adapter may create it only after verifying the dedicated service identity, kernel peer credentials, SELinux domain and active session. Its instance identifier is correlation metadata, never a bearer token. This is a type-level boundary only: it does not authenticate a process or replace the OS-backed transport resolver, SELinux policy, broker authorization or operation-time grant checks. See [Aurea AI Privileged Interface Security](AUREA-AI-PRIVILEGED-INTERFACE-SECURITY.md).

## 10. System-wide security architecture

The shared application identity and permission contracts are part of the wider Aurea Security design. Aurea Security does not introduce a competing application API or permission broker: it coordinates these existing contracts with OS-backed identity resolution, secure IPC adapters, cryptographic services, key management, audit and data-classification policy. The complete ownership map, trust boundaries, data-protection requirements and implementation sequence are documented in [Aurea Security Architecture](AUREA-SECURITY-ARCHITECTURE.md). That document distinguishes approved architecture from runtime protections that remain unimplemented.
