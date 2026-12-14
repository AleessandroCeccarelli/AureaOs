# AureaOS System OSD and Credential Interaction

## Status

Architecture decision and shared API foundation. This document does not claim
that the OSD surface, secure keyboard field, NetworkManager SecretAgent or
end-to-end credential delivery are implemented yet.

## Product rule

AureaOS has one system-owned interaction service for transient desktop
surfaces and one credential interaction path for secrets. Bluetooth, Wi-Fi,
VPN and future system authentication must not each invent their own password
dialog, keyboard handling or secret transport.

The visual reference is Windows 11: concise native prompts, clear service
identity, explicit primary/cancel actions, predictable focus, and notifications
that do not impersonate interactive dialogs. AureaOS keeps its own Fluent-based
visual identity, semantic theme tokens, rounded translucent surfaces, blur,
shadow, motion and accessibility behavior.

## Service boundaries

### System OSD and Notifications

The existing `aurea_desktop_api::notifications` module is the producer-facing
notification contract. The system notification service owns source identity,
presentation, grouping, history, urgency, actions and dismissal. Notifications
are passive unless an explicit action is selected. They must not be used as a
substitute for credential prompts.

The OSD presentation layer is responsible for native transient surfaces:
notifications, progress/status feedback and interactive system prompts. It
must not own NetworkManager or BlueZ protocol logic.

### Credential Interaction Broker

The new `aurea_desktop_api::credential_interaction` module defines the shared
secret-entry vocabulary:

- opaque request identifiers;
- purpose and input-kind metadata;
- bounded, validated presentation metadata;
- a non-cloneable, non-serializable, redacted `SecretInput`;
- submitted, cancelled and timed-out outcomes.

The API contract is transport-independent. A future trusted IPC service must
authenticate the requesting peer, bind every response to that peer and request
ID, enforce timeouts/rate limits, reject stale requests and never broadcast
secret values to ordinary desktop clients.

The request presentation contains no secret. Secret values must not enter
notification history, clipboard, clipboard history, application text
insertion, logs, crash reports, AI context, screenshots or ordinary settings
snapshots. The trusted input surface should be excluded from Aurea Capture and
other visual-awareness consumers.

### Trusted input surface

Use the existing physical keyboard and active XKB layout. Do not create a
second keyboard implementation. The compositor routes key events to the
active trusted system prompt while it owns input focus; unrelated Wayland
clients must not receive those events.

The prompt supports:
- password/passphrase input with bounded UTF-8 length and optional reveal;
- numeric passkeys with exact digit count;
- legacy Bluetooth PIN input with strict bounded printable ASCII;
- explicit Submit and Cancel;
- Escape cancellation and predictable Tab/Enter behavior;
- clearing the input buffer after submission, cancellation or timeout.

The UI must use a dedicated protected input state, not
`DesktopInteraction::CommitInputText`, the generic clipboard path or an
ordinary application text field. The secure-input claim is limited to the
AureaOS-owned buffers and routing: final D-Bus protocol adapters may need to
create protocol-required strings, whose copies are outside the UI buffer's
zeroization guarantee.

## Platform adapters

### Bluetooth

BlueZ `org.bluez.Agent1` remains the protocol adapter. Map RequestPinCode and
RequestPasskey to the trusted input surface; map RequestConfirmation to a
numeric comparison dialog; map RequestAuthorization and AuthorizeService to
explicit allow/deny prompts; map DisplayPinCode and DisplayPasskey to
read-only code presentation. Do not auto-accept Just Works or silently trust
a peer.

The Agent1 capability must reflect the actual UI capability. Keep
`DisplayYesNo` until the secure keyboard input route is connected and
available; then advertise `KeyboardDisplay`.

### Wi-Fi and VPN

The current NetworkManager integration is read-only status monitoring. It is
not a SecretAgent and does not currently receive `GetSecrets` requests.

Add a dedicated NetworkManager SecretAgent adapter using the supported
NetworkManager D-Bus AgentManager/SecretAgent protocol. It must translate
`GetSecrets` into a Credential Interaction request and return the submitted
secret only to the matching NetworkManager invocation. Handle cancellation,
request flags, existing saved secrets, retry after authentication failure,
connection identity and stale requests. Never put secrets in the network
status monitor or its snapshots.

VPN credential requests should use the same path where NetworkManager's
SecretAgent protocol is applicable. Other VPN providers require their own
thin adapter to the same broker, not a second UI.

### System authentication

PAM integration is a later adapter. It must use a trusted system-owned
authentication conversation and must not expose administrator or unlock
passwords to application surfaces.

## Windows behavior as UX reference

Adopt the user-visible flow, not Microsoft's internal implementation:

1. User initiates Connect/Pair/Unlock.
2. The system shows a contextual prompt naming the network/device/service.
3. The user enters the requested value with the normal keyboard.
4. The system offers explicit primary and cancel actions.
5. The secret is delivered only to the waiting platform operation.
6. The prompt closes on success, cancellation, timeout or peer disappearance.
7. A failed authentication gives a useful error and permits a deliberate retry.

Passive notifications remain separate from this flow. Critical system prompts
may be visually elevated and must not silently disappear while the user is
entering a value.

## Implementation sequence

1. Shared API contract: completed in
   `aurea_desktop_api::credential_interaction`.
2. Connect a bounded request/response broker to Shell and the compositor's
   trusted input surface.
3. Implement OSD surface lifecycle, focus, keyboard routing and accessibility.
4. Connect BlueZ PIN/passkey requests to the broker; only then change Agent1
   capability to `KeyboardDisplay`.
5. Implement NetworkManager SecretAgent and connect Wi-Fi/VPN requests.
6. Add notification-service presentation and action routing on the same OSD
   layer, without merging passive notification history with secrets.
7. Add targeted tests for queue saturation, peer authorization, cancellation,
   timeout, buffer clearing, redaction and protocol response routing; then
   validate on real hardware.

## Security invariants

- Fail closed on unavailable UI, expired requests, full queues or lost peers.
- No silent acceptance, automatic trust or secret persistence by default.
- No secret in Debug output, telemetry, notification history or general logs.
- Secret requests are short-lived and scoped to one authenticated caller.
- The system input surface owns keyboard focus until completion/cancellation.
- AI, screen capture, clipboard and ordinary application text insertion cannot
  read protected prompt contents.
- Zeroization is best-effort for owned buffers; do not claim it erases copies
  made by allocators, D-Bus libraries, drivers or the kernel.
