- `PermissionBrokerService`: orchestration of policy evaluation, active-grant reuse, explicit consent, grant creation, listing and revocation through injected trusted adapters. It also exposes an operation-time check that re-evaluates current policy and authoritative grant state; callers must use it at each protected service boundary.
- `AuthorizedNotificationProvider`: authenticated notification entry point that checks the caller's current `notifications` grant before publishing or dismissing, then delegates to the notification backend. The backend must still enforce notification ownership and rate limits.
- `AuthorizedWindowManagementProvider`: authenticated window-management entry point that checks the current `window-management` grant before delegating commands. The compositor/window manager must still verify that each target window belongs to the caller and enforce focus and workspace policy.
- `AuthorizedCaptureProvider`: checks current screen-capture authorization and independently checks system-audio and microphone capabilities for recording requests. Combined audio recording requires both grants. It returns the capture core's permission value; source acquisition and revocation-driven shutdown remain the responsibility of the trusted capture service. The `revalidate_session_for` operation re-checks grants during capture, transitions the capture coordinator to `Revoked` on denial or broker failure, and synchronously delegates source shutdown through `CaptureSourceController`; a concrete compositor/PipeWire controller and active worker integration remain outstanding.
- `AuthenticatedCallerResolver`: resolves a unique D-Bus message sender through bus-provided UID/PID credentials and trusted installed-application metadata; rejects ambiguous or unavailable identities.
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