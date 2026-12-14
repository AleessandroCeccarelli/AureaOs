<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Privacy & Security — Unified Access Control Architecture

- Status: approved architecture direction; existing application permission contracts are the first implementation foundation. The OS-wide policy center and its provider integrations are being implemented incrementally.
- User interface: one native **System Settings → Privacy & Security** category. There are no separate permission applications or per-service pop-up settings windows.
- Visual ownership: Aurea Human Interfaces and AureaOS theme tokens. macOS is the functional reference for organization and consent clarity, not a visual template.

## 1. Product decision

Privacy & Security is the central place where a user can understand and control which applications, system services and connected devices may access protected OS capabilities.

The user must be able to inspect current access, see which component requested it, understand why it is needed, choose a policy, and revoke access later. The same policy must be enforced by the service that owns the protected operation; hiding a control or disabling a UI item is never authorization.

The center is a unified experience, not a monolithic implementation. Each protected capability remains owned by its responsible service and registers a narrow permission provider with the central policy/broker layer.

## 2. One policy model, multiple independent providers

The architecture separates four responsibilities:

1. **Privacy & Security UI** — overview, category navigation, app list, permission history, current grants, policy controls and revocation. It never accesses devices or protected data directly.
2. **Access policy and permission broker** — evaluates requests, applies defaults, manages grants, records decisions, handles expiry and revocation, and exposes operation-time authorization checks.
3. **Capability providers** — independently owned adapters for Bluetooth, camera, microphone, screen capture, location, files, clipboard, network, notifications, AI context and other protected resources. Providers describe available resources and enforce decisions at their own service boundary.
4. **Trusted identity and storage adapters** — authenticate applications/services using OS-provided identity, and store policy/grant records in protected user/system storage. UI-supplied names, paths, PIDs or application IDs are not trusted identities.

The existing `aurea-desktop-api::application::PermissionBroker`, `CapabilityPolicy`, `PermissionBrokerService`, `GrantRepository` and authorized provider wrappers remain the application-facing contract foundation. They must be evolved and integrated, not duplicated by a second app-permission system. Hardware/device permissions and system-service access will use the same policy vocabulary and broker principles, with typed principals and resource scopes appropriate to those domains.

## 3. Policy decisions and lifetimes

Every permission provider must support an explicit policy state appropriate to its capability:

- **Ask** — default for sensitive access; show an AureaOS-owned consent request when the operation is attempted.
- **Allow** — permit only the named principal, capability and resource scope.
- **Block** — reject the request at the provider boundary.

A grant must state its scope and lifetime. Session grants expire at logout. Persistent grants are allowed only for capabilities whose risk and identity model support them, and only after explicit user consent. One-time grants may be added for short operations such as a single file selection or screen-share session. A blanket “trusted device” or “trusted app” flag must never silently grant unrelated capabilities.

Revocation must take effect at operation time. Long-running sessions (screen capture, microphone capture, camera streams, file handles and similar resources) must receive revocation and stop or release the protected resource. Cached UI state is not authoritative.

## 4. Privacy & Security navigation

The central page is planned as these independently implemented modules:

| Module | Protected capability / responsibility |
|---|---|
| Overview | Recent requests, active grants, blocked requests, quick access to sensitive permissions |
| Application permissions | Per-application grants, declared capabilities, request history and revocation |
| Location services | System location availability and scoped application access; no location provider is assumed to exist yet |
| Camera | Camera device discovery, per-app consent, active-use indicator and stream revocation |
| Microphone | Input device access, per-app consent, active-use indicator and capture revocation |
| Screen & system audio | Display/window capture and system-audio recording, separately authorized |
| Bluetooth services | Per-device, per-profile access; pairing, device trust and service authorization remain distinct |
| Network access | Per-app network policy and privileged network configuration, with clear distinction from ordinary connectivity |
| Files & folders | User-selected file/folder scopes, removable access and portal-mediated access |
| Clipboard | Current clipboard read/write and clipboard-history access as separate capabilities |
| Notifications | Per-app notification delivery, sensitive preview and notification actions |
| AI & context | Screen context, selected text, files, microphone and remote-provider processing as separate grants |
| Diagnostics & sharing | Diagnostic bundles, audit data export and explicit sharing scope |

The module registry may grow as services are implemented. A listed module must show Planned or In Progress until its provider, consent flow and enforcement are connected. The UI must never imply that an unimplemented permission is being enforced.

## 5. Bluetooth integration rules

Bluetooth & Devices remains responsible for adapter power, visibility, discovery, pairing, connection and device removal.

Privacy & Security owns the durable user-facing service permissions for paired peers. Each service/profile is a separate resource. The policy key must use a stable, privacy-reviewed device identity rather than a BlueZ object path, because object paths are session-local. Do not expose Bluetooth addresses in ordinary UI, logs or application APIs. Device pairing, BlueZ `Trusted`, connection state and per-service authorization are independent states.

The current session-scoped Bluetooth rule prototype is temporary. It demonstrates Ask/Allow/Block enforcement in Agent1 but is not a persistent policy store and must be migrated to the shared access-control model before being presented as a complete Privacy & Security feature.

## 6. Capability ownership and separation

- **Camera / microphone / screen capture:** the media/capture provider owns device/session lifecycle; the policy broker authorizes every start and supports active-session revocation.
- **Bluetooth:** BlueZ owns pairing keys and link state; AureaOS policy owns per-service user consent. Never duplicate BlueZ bond secrets in Wallet or the permission database.
- **Files:** use file descriptors and scoped portal grants, not broad path-based trust.
- **Clipboard:** read current selection, write clipboard and read/clear history are separate capabilities.
- **Network:** NetworkManager owns connection profiles and connectivity; app network policy is not a replacement for firewall or system network configuration.
- **AI:** inference, remote processing, screen context, microphone and file access are separate grants. AI must never inherit Wallet access or secrets.
- **Credentials / passkeys:** a credential broker mediates authentication. Applications and AI providers never receive raw private keys or unrestricted Wallet access.
- **Notifications:** application identity and notification ownership are checked at the notification service boundary.

## 7. Security invariants

- Deny by default when identity, policy, storage or provider state is unavailable.
- Authenticate the caller from trusted OS transport credentials and installed metadata; never trust a caller-supplied app name, PID or ID.
- Authorize every protected operation at the service boundary.
- Scope grants to a principal, capability, resource and lifetime; avoid broad wildcard grants.
- Separate pairing, trust, connection and service permission.
- Keep secrets out of policy records, logs, clipboard and consent history.
- Record grant, denial and revocation events with bounded, privacy-conscious metadata.
- Make revocation effective for both future requests and active sessions.
- A missing provider or unavailable consent surface fails closed for sensitive capabilities.
- Do not silently downgrade from a stronger permission or security mode to a weaker one.

## 8. Implementation sequence

1. Unify the existing application PermissionBroker vocabulary with a generic OS access-policy model; define principal, capability, resource scope, decision, grant lifetime, provider registration and audit event contracts.
2. Implement the central policy service and repository adapters. Keep storage replaceable; do not make a process-local map look persistent.
3. Connect Privacy & Security overview and the modular Settings registry to provider snapshots and revocation actions.
4. Migrate Bluetooth Agent1 from its temporary session-only controller to the shared broker; add stable device identity and protected persistence only after privacy review.
5. Integrate clipboard, notification, capture, network and file providers one by one, each enforcing operation-time checks.
6. Add active-session revocation, session-end cleanup, audit history and hardware validation.
7. Mark each Settings module Ready only when its complete enforcement path is verified.

## 9. Current implementation boundary

The application permission contract foundation and several authorized provider patterns already exist. Bluetooth currently has a session-only Ask/Allow/Block prototype in Agent1. There is not yet a production OS-wide policy daemon, trusted service identity resolver for every provider, durable cross-domain policy repository, unified consent surface, or complete revocation wiring for all protected capabilities. Those are explicit implementation tasks, not assumed features.
