# AureaOS System OSD, Notifications and Credential Ownership

## Status

Architecture decision and shared API foundation. The shared notification and
credential contracts exist, but the system OSD runtime, push-delivery
integration, trusted credential UI and platform adapters are not yet complete.

## Product rule

OSD, local notifications and push notifications are system-level capabilities.
They share the Aurea Desktop API and are presented consistently by AureaOS,
regardless of which first-party or authorized third-party application
originated them.

Authentication is a separate domain. The authentication service remains the
owner of authentication workflows, credential requests, policy and secret
delivery. Bluetooth, Wi-Fi, VPN and other clients request authentication from
that service. They do not own password dialogs, and the OSD does not become an
authentication service or a credential store.

The visual reference is Windows 11: concise native prompts, clear source
identity, explicit actions, predictable focus and unobtrusive notifications.
AureaOS keeps its own Fluent-based identity, semantic theme tokens, rounded
translucent surfaces, blur, shadow, motion and accessibility behavior.

## System-level notification architecture

### Aurea System OSD

The OSD is the system-owned presentation layer. It renders and coordinates
system surfaces such as:
- notification toasts and notification-center entries;
- push-notification presentations;
- transient status and progress feedback;
- system-owned non-authentication notices and confirmations.

It owns placement, stacking, animation, display lifetime, monitor/workspace
awareness, accessibility and visual consistency. It does not implement
application-specific business logic, push network transports, BlueZ or
NetworkManager authentication protocols.

### Aurea Notifications service

The notification service is the system-level broker and policy owner. It
accepts notification requests through the shared Desktop API, authenticates
and identifies producers at the IPC boundary, validates content and actions,
applies urgency and Do Not Disturb policy, groups notifications, manages
history and dispatches user actions to the originating authorized producer.

The existing `aurea_desktop_api::notifications` module is the producer-facing
contract. Applications and system components use this API; they must not
create their own notification surfaces or private notification centers.

### Push notifications

Push delivery is also system-level. A dedicated push-delivery adapter/service
will receive remote events, validate the registered application/service
identity and subscription, apply delivery policy, and submit an ordinary
notification request to Aurea Notifications. The OSD then presents it using
the same system pipeline as local notifications.

Push transport/provider integration is deliberately separate from both the
OSD renderer and the notification API. Provider credentials and subscription
secrets belong to the relevant protected system service, not notification
payloads or application-visible notification history. The transport/provider
choice and registration lifecycle must be specified before implementation;
this document does not assume a particular vendor or protocol.

### Shared API rule

The Desktop API is the stable contract for first-party applications and
authorized third-party integrations. Keep contracts technology-independent
and modular:
- notification producers publish requests and receive opaque identifiers;
- the notification center exposes user-level controls and history operations;
- push adapters deliver validated events into the notification service;
- OSD presentation remains an internal system responsibility.

No application may spoof another producer's identity, choose its own trusted
urgency, rewrite timestamps/history, or bypass system policy.

## Authentication ownership and boundaries

The authentication service remains the sole owner of authentication
transactions and credential handling. The OSD may display a trusted
authentication surface only when explicitly invoked by that service, but it
does not own the request lifecycle, decide whether a peer is trusted, store
credentials, or deliver secrets to Bluetooth/Wi-Fi itself.

Bluetooth, Wi-Fi and VPN integrations are protocol adapters/clients:
1. a platform operation requests authentication;
2. its adapter forwards the request to the authentication service;
3. the authentication service validates the requester and owns the transaction;
4. a trusted system surface is presented through the OSD/compositor when user
   input or confirmation is required;
5. the response returns to the authentication service;
6. the authentication service returns the result only to the matching
   platform operation.

The existing `aurea_desktop_api::credential_interaction` module is a shared
contract foundation, not a transfer of ownership to the OSD. Its broker and
transport must be hosted by the authentication service (or a tightly scoped
authentication subsystem), with authenticated peer identity, request binding,
timeouts, cancellation, stale-request rejection and fail-closed behavior.

### Trusted input surface

Use the existing physical keyboard and active XKB layout. Do not create a
second keyboard implementation. The compositor routes key events to the
active trusted authentication prompt while it owns input focus; unrelated
Wayland clients must not receive those events.

The prompt supports bounded password/passphrase input, exact-length numeric
codes, bounded Bluetooth PIN input, explicit Submit/Cancel, Escape
cancellation and predictable Tab/Enter behavior. It uses a dedicated protected
input state, never generic text insertion or clipboard APIs.

Secrets must not enter notification payloads/history, clipboard, application
text insertion, logs, crash reports, AI context, screenshots or ordinary
settings snapshots. Protected prompt contents are excluded from Aurea Capture
and visual-awareness consumers. Zeroization is best-effort for owned buffers;
protocol libraries and external copies are outside that guarantee.

## Platform adapters owned by authentication

### Bluetooth

BlueZ `org.bluez.Agent1` is a platform adapter. RequestPinCode and
RequestPasskey become authentication-service requests; RequestConfirmation
becomes a numeric comparison; RequestAuthorization and AuthorizeService
require explicit allow/deny; DisplayPinCode and DisplayPasskey are read-only
presentations. Do not auto-accept Just Works or silently trust a peer.

The Agent1 capability must reflect the actual trusted input capability. Keep
`DisplayYesNo` until secure keyboard entry is fully connected and available;
only then advertise `KeyboardDisplay`.

### Wi-Fi and VPN

The current NetworkManager integration is read-only status monitoring. It is
not a SecretAgent and does not currently receive `GetSecrets` requests.

A dedicated NetworkManager SecretAgent adapter must forward credential
requests to the authentication service and return a submitted secret only to
the matching NetworkManager invocation. Handle cancellation, request flags,
saved-secret behavior, retry after authentication failure, connection identity
and stale requests. Never put secrets in network status snapshots.

VPN providers that use NetworkManager follow the same adapter path. Other
providers use thin protocol adapters to the authentication service, not
separate credential dialogs.

### System authentication

PAM and unlock/administrator authentication are future adapters to the same
authentication owner. They must not expose credentials to application
surfaces.

## Implementation sequence

1. Shared notification API: producer and notification-center contracts,
   urgency/category/lifetime vocabulary, DND delivery decisions and
   metadata-only lifecycle events in `aurea_desktop_api::notifications`.
2. Define a separate shared push-delivery API and provider registration model;
   keep transport/provider-specific code outside the OSD and notification
   renderer.
3. Implement the system notification broker: producer identity, validation,
   bounded queues, policy, grouping, history, action dispatch and Do Not Disturb.
4. Implement Aurea System OSD presentation and notification-center surfaces.
5. Define and implement the authentication-service broker and trusted prompt
   contract independently from notification history and push delivery.
6. Connect BlueZ and NetworkManager adapters to the authentication service.
7. Add targeted tests for authorization, queue limits, cancellation, timeout,
   action routing, push identity validation, secret redaction and stale
   requests; then validate on real hardware.

## Security and ownership invariants

- OSD renders system-owned surfaces; it is not the owner of authentication.
- Aurea Notifications owns notification policy and history.
- Push delivery is system-level and feeds the same notification pipeline.
- The authentication service owns authentication transactions and secrets.
- Bluetooth/Wi-Fi/VPN are protocol clients/adapters, not credential owners.
- Notification producers cannot spoof source identity or bypass system policy.
- Secrets never enter notification history, push payloads, logs, AI context,
  clipboard, screenshots or generic application input.
- Fail closed on unavailable UI, expired requests, full queues or lost peers.
