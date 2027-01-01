<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Desktop API

This crate is the canonical source of technology-independent contracts shared by AureaOS desktop components and, over time, application developers.

It must remain independent of compositor implementation details, the renderer, and any particular UI toolkit. It defines data types and service interfaces; it does not own service processes, IPC transport, authorization policy implementation or graphical presentation.

## Current modules

- `ai`: Aurea Intelligence ChatGPT connection metadata, bounded inference requests, explicit input payloads, typed events/errors, application action and context-provider descriptors, structured proposals and client/action/context-provider traits. Credential material and privileged host identity are excluded.
- `language`: shared writing-language catalog for the seven initial locales, spellcheck and dictionary request/result types, personal-dictionary change requests and typed service errors. These are API contracts, not an implemented dictionary engine or service.
- `application`: application API version, application identity, declared capabilities, manifest validation, bounded capability requests, broker decisions, grant records, authenticated-caller contracts, deny-by-default policy evaluation, application-scoped grant repository contracts, a process-local development repository adapter, policy/consent/storage orchestration with per-operation grant verification, authenticated notification and window-management adapters, trusted D-Bus caller-identity resolution boundaries, and authenticated session-end grant cleanup. AI host identity is kept in the separate `aurea-intelligence-host` crate.
- `ipc`: transport-independent application IPC versioning, request correlation IDs, stable D-Bus error names, timeout policy and per-application resource limits. These are shared contracts only; they do not implement a D-Bus connection or service runtime.
- `provider_lifecycle`: stable provider identity, independently versioned provider contracts, validated capability descriptors, immutable generation-bound snapshots, coalesced invalidations, explicit availability/access outcomes and a deterministic lifecycle coordinator. `snapshot_and_subscribe` must be atomic; implementations must use bounded invalidation queues, and reconnect requires a fresh snapshot. This module does not own service processes or transport connections.
- `provider_lifecycle`: stable provider identity, contract-versioned immutable snapshots, coalesced generation invalidations, explicit availability states, and a deterministic lifecycle coordinator that requires resynchronization after invalidation or reconnect. It is transport-independent and does not own service processes or transport connections.
- `appearance`: shared appearance and accessibility preference contracts.
- `notifications`: typed notification requests, notification-center policy and Do Not Disturb contracts.
- `credentials`: mediated WebAuthn/passkey assertion request and result contracts; private key material is never exposed.
- `windows`: application window-management intent contracts.
- `drag_drop`: shared source and destination contracts for MIME-based drag payloads, streaming providers, pointer-relative events, and copy/move action negotiation. Live surface-to-surface transfer currently uses the compositor-owned Wayland `wl_data_device` protocol; the API module defines application-facing types and does not add a second transfer transport.
- `accessibility`: session-wide assistive preferences and accessibility capability contracts; no screen reader, speech engine or hardware adapter is implied.
- `calendar` and `notes`: application-facing event and notes data/provider contracts; no calendar or notes storage/synchronization service is implied.
- Clipboard is deliberately not an application API module. Basic Copy/Paste uses the standard Wayland `wl_data_device` protocol owned by the AureaOS Wayland compositor; platform-specific adapters belong in the application host and must not define a parallel live-selection provider, private IPC transport or history subsystem. See [Clipboard Architecture](../../docs/architecture/AUREAOS-CLIPBOARD-AND-HISTORY.md).
- `desktop`, `desktop_interaction`, `display`, `hardware_monitor`, `input`, `keyboard`, `power`, `tiling`, `time`, `window_management` and `windows`: shared desktop, display, hardware-monitoring, input, power, layout, time and window-management contracts.
- `menus`: shared command identity, menu categories, capability-aware structured context-menu models, and bounded application context-menu request/invocation contracts. The proposed session-bus wire mapping is documented in `dbus/org.aureaos.Desktop1.ContextMenus1.xml`; the XML is an interface contract, not a running D-Bus service. Stable lowercase snake_case command and section IDs are mapped by `menu_wire`; do not derive wire IDs from Rust enum names, debug formatting or localized labels.
- `emoji` and `text_services`: shared emoji catalog/selection and text-insertion contracts. The separate `aurea-text-services` crate owns the in-process text/emoji service core.

## Application contract example

```rust
use aurea_desktop_api::application::{
    ApiVersion, ApplicationCapability, ApplicationId, ApplicationManifest,
    CURRENT_API_VERSION,
};

let manifest = ApplicationManifest {
    id: ApplicationId::new("it.aureaos.example").expect("valid application id"),
    name: "Example".to_owned(),
    version: "1.0.0".to_owned(),
    api_version: ApiVersion::new(
        CURRENT_API_VERSION.major,
        CURRENT_API_VERSION.minor,
    ),
    summary: Some("An example AureaOS application".to_owned()),
    capabilities: vec![ApplicationCapability::Notifications],
    ai: None, // Add AiApplicationDeclaration when publishing AI tasks or app actions.
};

manifest.validate().expect("compatible application manifest");
```

A declared capability is only a request. It is not a permission grant and must never be treated as proof of authorization.

## Stability status

The crate is an evolving internal workspace contract and an initial public-API foundation. The normative system policy contract is version 2.0.0; this is not a declaration that every provider integration or every API module is production-complete. The `ai` module defines public request and app-action contracts only. AureaOS Roma connects to OpenAI/ChatGPT through a private Host-owned provider bridge; ordinary applications cannot select a provider or access OpenAI credentials. The ChatGPT adapter, account connection, credential storage, AI D-Bus transport, app action discovery/dispatch, consent UI and production authorization remain unimplemented. See [ChatGPT Integration and Capability Bus](../../docs/architecture/AUREAOS-ROMA-CHATGPT-INTEGRATION-AND-CAPABILITY-BUS.md). The separate `aurea-intelligence-host` crate owns the future trusted host identity boundary. It is not yet a released external SDK. D-Bus session bus is the selected transport, but no production service implementation, concrete D-Bus credential provider, OS process/application resolver, consent UI, policy configuration loading, installer-consumed manifest format, language bindings or third-party certification process is available.

The in-memory grant repository is a development adapter only: its records are process-local, are not durable and must not be used as the production permission store. The Shell has a durable storage-backed grant repository integration, but the complete production identity, consent, policy-configuration and service-adapter rollout is not yet complete. The authoritative design and security model is documented in [AureaOS Application API Architecture](../../docs/architecture/AUREAOS-APPLICATION-API-ARCHITECTURE.md) and [D-Bus Service Interfaces](../../docs/architecture/AUREAOS-DBUS-SERVICE-INTERFACES.md). External developers should also read the [Application Developer Guide](../../docs/development/APP-DEVELOPER-GUIDE.md).
