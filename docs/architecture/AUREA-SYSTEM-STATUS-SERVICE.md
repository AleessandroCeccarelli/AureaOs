<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS System Status Service

## Status

**Implemented source foundation:** shared Dock status snapshot contract, Shell-to-compositor publication path, read-only NetworkManager provider, BlueZ service and inventory monitors, Shell-owned Bluetooth inventory projection, and asynchronous Bluetooth control commands with inventory-validated Shell entry points. **Not yet build- or hardware-validated.** Audio device controls, clock scheduling and additional peripheral discovery remain pending. Bluetooth Agent1 pairing and the native secure credential-entry source path are implemented but still require build, CI and Fedora hardware validation.

## Ownership

- `aurea-desktop-api` owns the technology-independent `DockSystemStatusSnapshot` and `DockSystemStatusController`.
- `aurea-system-status` owns provider lifecycle and platform adapters. Each adapter is isolated by capability.
- The Shell owns session lifecycle, receives provider events and projects them into its desktop state.
- The compositor captures immutable snapshots and renders them. It must not probe D-Bus, NetworkManager, PipeWire, BlueZ or hardware.
- Human Interfaces owns symbol semantics and visual assets.

No provider is allowed to expose credentials, SSIDs, MAC addresses, connection secrets or raw device identifiers to the Dock presentation contract.

## NetworkManager provider

The first provider is read-only and uses the system D-Bus API exposed by Fedora NetworkManager. It runs on a dedicated worker thread, retains its D-Bus connection between polls, retries connection after bus/service loss, and publishes only changed snapshots through a bounded one-slot channel. The Shell drains updates without blocking its event loop.

The provider reads the NetworkManager global state, wireless-radio setting, active connection type, active device and wireless access-point signal strength or Ethernet negotiated speed. It does not activate/deactivate connections, change radio settings, inspect secrets, or expose network names and addresses.

Mapped states:

| NetworkManager observation | AureaOS status |
|---|---|
| D-Bus/provider unavailable | `Unavailable` |
| No active connection and Wi-Fi radio disabled on a wireless device | `WirelessDisabled` |
| No active connection and wireless device enabled | `WirelessDisconnected` |
| No active connection and wired device present without wireless device | `EthernetDisconnected` |
| Active Wi-Fi connection | `Wireless { signal_percent }` |
| Active Ethernet connection | `Ethernet { speed }` |
| Other/no matching active connection | `Disconnected` |

Only known Ethernet speed values are mapped; unknown speeds remain `None`. Wireless strength is clamped to 0–100. The provider treats NetworkManager states below connected-local as not connected. A later refinement may distinguish connecting, local-only and internet-validated states once the Dock product model exposes those states.

The current implementation polls at a two-second interval. This is intentionally a small first integration, not the final event-driven subscription strategy. D-Bus calls run off the Shell/compositor event loops. Provider shutdown requests cancellation and does not synchronously wait for a potentially blocked D-Bus call.

## Next adapters

1. **Audio:** PipeWire/WirePlumber default output, mute and volume; device selection and session metadata remain service-owned.
2. **Bluetooth:** BlueZ adapter power, connected-device count, discovery, known-device connection/removal and pairing lifecycle; pairing remains an explicit user-mediated flow.
3. **Clock:** locale/time-zone-aware clock and date projection, updated on minute boundaries and time-change events.
4. **Peripherals:** removable storage, printers and other non-essential indicators, with bounded identity and overflow grouping.

Each adapter must publish only its own typed state, degrade independently when unavailable, and never prevent desktop startup. Audio, network and Bluetooth remain fixed essential Dock controls; only additional services can enter overflow.

## Validation gate

Before claiming runtime availability, build and test on Fedora Linux 45, verify NetworkManager D-Bus property behavior on wired and wireless hardware, test radio-off/disconnect/reconnect/service-restart paths, inspect thread shutdown, and validate the Dock state visually on the Lenovo reference hardware. The current source change has not passed those gates.


## Additional service presence adapters

The provider crate now exposes two independent read-only monitors:

- **BlueZ** checks ownership of `org.bluez` on the system bus. This reports service availability only; it does not claim that a Bluetooth adapter is powered, discoverable or paired.
- **PipeWire** checks the standard per-user `$XDG_RUNTIME_DIR/pipewire-0` socket. This reports endpoint availability only; it does not claim that an output device is selected, unmuted or active.

Both publish bounded latest-value events on dedicated workers and can be consumed without blocking the Shell loop. The Settings pages remain the sole user-facing place for service configuration. Device enumeration and real control actions are separate follow-up work; no synthetic device states are presented.


## Shell session integration

The BlueZ availability monitor is started by the Shell application entry point and owned by `ShellRuntime`. The runtime polls its bounded receiver during the normal event-loop iteration, updates only the Bluetooth service-availability bit in the semantic status model, and republishes the Dock snapshot when that bit changes.

This deliberately preserves the distinction between service availability and adapter state: BlueZ being present does not imply that a controller is powered, discoverable, paired or connected. Those states must come from the next ObjectManager-backed adapter/device snapshot implementation.

The PipeWire endpoint monitor is currently available as an independent provider but is not yet projected into user-facing audio state. The Dock audio volume/mute fields must only be populated by a real PipeWire/WirePlumber control adapter, never by inferring values from socket presence.


## BlueZ adapter and device inventory

The Bluetooth provider now includes a read-only ObjectManager inventory query and a dedicated bounded polling monitor. It projects BlueZ `Adapter1` objects into adapter records (object path, display alias/name, powered, discoverable and discovering) and `Device1` objects into device records (object path, alias/name, paired, connected and trusted). Records are sorted deterministically before publication.

Device Bluetooth addresses are intentionally not copied into the Shell-facing inventory; the D-Bus object path is used as the session-local identity. The inventory monitor publishes complete snapshots only when they change and never blocks the Shell event loop. When BlueZ exposes the optional `org.bluez.Battery1.Percentage` property, the provider carries its validated 0–100 value through the Shell presentation model; unsupported or unknown battery levels remain absent rather than being estimated.

This is inventory groundwork, not yet a complete user-facing Bluetooth settings implementation. The Shell starts both BlueZ monitors, drains inventory snapshots during the normal lifecycle loop, and maps provider records into a technology-independent `BluetoothInventoryState` owned by `DesktopState`. The Dock Bluetooth projection is derived from actual powered-adapter and connected-device counts; when BlueZ becomes unavailable, stale inventory is cleared. The Settings surface can consume adapter and peer records without depending on `aurea-system-status` or BlueZ types.


## Bluetooth command boundary

The BlueZ adapter now exposes a typed control boundary for adapter power, discovery start/stop, known-device connect/disconnect and removal of a device with its stored pairing. The D-Bus calls use zbus blocking proxies and are therefore isolated behind `BluetoothCommandService`, which owns a dedicated worker and a bounded request queue. Shell callers submit commands without waiting for D-Bus; completion events carry a request ID, operation kind and success/error result.

The Shell starts this worker with the session, exposes non-blocking submission and drains completions during its event loop. Completed results are retained in a small bounded Shell queue for the Settings interaction layer. A full command queue is reported as busy rather than silently dropping the request.

Pairing is exposed as a separate explicit BlueZ operation and is mediated by the registered Agent1 worker described below. It never silently grants trust. These operations are source-level foundations and have not yet been build- or hardware-validated.


### Bluetooth Settings action facade

ShellRuntime now exposes intent-level methods for powering a known adapter, starting/stopping discovery, connecting/disconnecting a known device and removing a known device from a selected adapter. Each method verifies that the referenced adapter/device is still present in the latest Shell inventory before queueing the operation. This keeps D-Bus object paths inside the service boundary and gives the Settings layer stable, user-oriented actions rather than requiring it to construct low-level commands.

Accepted operations still complete asynchronously. The Settings interaction layer must correlate request IDs with completion results and present actionable errors; a successful D-Bus method return is not a substitute for refreshing the inventory and confirming the resulting state. The BlueZ `org.bluez.Agent1` object is now implemented on a dedicated zbus worker. It exports Release, RequestPinCode, DisplayPinCode, RequestPasskey, DisplayPasskey, RequestConfirmation, RequestAuthorization, AuthorizeService and Cancel. The service registers with `org.bluez.AgentManager1`, requests the default-agent role, unregisters on session shutdown and retries registration if BlueZ is not yet available. The Shell starts and retains this worker with the session.

The Shell exposes non-blocking prompt retrieval and explicit decision submission for the Settings interaction layer. Explicit `PairDevice` is now a separate BlueZ operation, so the pairing process enters Agent1 rather than relying on an implicit connection side effect. A separate `SetDeviceTrusted` operation controls BlueZ trust and Shell rejects trust changes for devices that are not paired. Successful pairing does not automatically set the BlueZ Trusted property.

The D-Bus adapter and broker are implemented, but end-to-end behavior is not yet verified on Fedora hardware. Settings still needs to render and handle the prompts, and Agent1 registration, cancellation, all I/O capability combinations and BlueZ restart behavior must be validated before marking pairing Ready.

The platform provides a bounded `PairingRequestBroker` behind the registered Agent1 worker. It carries typed Agent1 prompts to Shell/Settings, correlates them by request ID, validates PIN/passkey decisions, applies a finite decision timeout, and fails closed if the UI consumer is absent or the queue is full. Informational passkey-display events do not wait for a decision. Shell owns the Settings-facing endpoint and can cancel all pending prompts for a peer. This is an implemented source-level pairing path, but it is not yet a user-ready feature until the Settings prompt UI and Fedora hardware validation are complete.


### Bluetooth pairing prompt projection

The Shell lifecycle now drains Agent1 prompts into a technology-independent `BluetoothPairingPromptState` model owned by `DesktopState.bluetooth`. The model retains only the request ID, session-local device object path and typed prompt details so the unified Settings surface can render confirmation, authorization and informational display states without importing platform D-Bus types. PIN/passkey values supplied by the user are not stored in desktop state; they are submitted directly to the broker. Accepted decisions remove the corresponding prompt from the Shell model, and BlueZ cancellation removes prompts for the affected peer. The Settings presentation and input handling are still pending; no claim of end-to-end usability is made.


The Shell also reconciles pending Agent1 requests against every complete BlueZ inventory snapshot. Prompts are removed when their peer disappears, and the matching broker requests are cancelled immediately rather than waiting for the Agent1 timeout. Prompts arriving after their peer has already disappeared are rejected before they reach the Settings model. The presentation queue is capped at 16 requests, and duplicate request IDs update the existing entry. These safeguards prevent stale object paths and unbounded prompt accumulation; they do not replace the still-pending Settings UI.


The bounded Settings projection also enforces broker consistency at capacity: before admitting a new prompt when the 16-entry presentation limit is reached, Shell cancels the oldest request by request ID in the pairing broker and removes its visible entry. This avoids leaving an Agent1 method blocked for a prompt that has been evicted from the UI queue.


## Bluetooth Settings render projection

The Desktop API now defines a bounded, owned `BluetoothSettingsPresentation` contract and a shared Shell-to-compositor controller. The Shell publishes adapter rows, peer rows and typed Agent1 prompt details from its technology-independent inventory; the contract caps adapters, devices and pending prompts and contains no user-entered PIN/passkey fields. The compositor captures the latest immutable copy in `RenderScene`, and the System Settings artwork consumes it for the Bluetooth & Devices page. Inventory changes participate in the artwork cache revision so device and pairing updates invalidate the rendered page instead of remaining stale.

The current page renders live adapter availability/power, discovered or paired peer rows, trust status and a pending pairing prompt with comparison passkeys where applicable. Adapter power/discovery, peer Pair/Connect/Disconnect, trust toggling, forgetting paired devices and explicit pairing authorization are wired through pointer hit targets and typed Shell interactions. PIN/passkey requests now open a compositor-owned secure credential surface. The shared `SecretInputController` stores input in a fixed-size zeroized buffer, publishes only request metadata and entered-byte count to render frames, validates PIN/passkey input, and returns a one-shot `SecretInput` to the Shell. The compositor captures all keyboard input while the prompt is active; Escape cancels, Backspace edits, Enter submits, and pointer clicks are confined to the modal surface. The request expires before the Agent1 broker timeout and is cleared on cancellation, peer removal or session shutdown. This is source-level integration only: the Settings page must not be marked Ready until compilation, automated tests and Fedora hardware validation pass.


The Bluetooth Settings page routes adapter power and discovery controls, peer Pair/Connect/Disconnect actions, explicit trust/untrust toggles, Forget for paired peers, and Accept/Reject decisions for passkey comparison or service authorization through typed `DesktopInteraction` messages. Forget resolves the owning adapter from the BlueZ device object path instead of assuming the first adapter. The Shell validates current adapter/device identities and dispatches operations through the dedicated BlueZ worker; pairing decisions return through the Agent1 broker. PIN/passkey entry is routed through the compositor-owned `SecretInputController`; submitted credentials are delivered once to the matching Agent1 request and never enter the ordinary Bluetooth presentation snapshot.


## Bluetooth Settings: visibility, discovery and service authorization

The Bluetooth & Devices page follows a single-pane settings flow: a master adapter power control, a separate Visible/Hidden control backed by BlueZ `Adapter1.Discoverable`, an explicit Search for devices action backed by discovery, then distinct Known and paired devices and Nearby devices lists. Device rows keep connection, trust and Forget actions separate. Power-off, visibility and scanning are independent states; making the computer hidden does not disable Bluetooth or prevent an explicitly initiated scan.

BlueZ Agent1 `AuthorizeService` requests are presented with the requested service UUID and explicit Allow/Reject decisions. This is the security boundary for access to individual Bluetooth services (for example, profiles exposed by a paired accessory); pairing or device trust alone is not treated as blanket authorization. The current implementation asks at request time and does not yet persist per-service allow/deny rules. A persistent permission matrix must be added only with a well-defined service/profile inventory and policy storage, rather than pretending BlueZ's device-wide `Trusted` flag is a per-function permission.


### Bluetooth service/profile inventory

The BlueZ `Device1.UUIDs` property is projected as a bounded list of advertised service/profile identifiers for each device. The Settings presentation currently recognizes common audio, hands-free, HID, file-transfer, battery and device-information profiles; unknown UUIDs remain visible as an unclassified service rather than being silently discarded. The list is descriptive and is not itself an authorization grant. Actual access is mediated at use time by Agent1 `AuthorizeService`, which presents the requested UUID and requires an explicit user Allow/Reject decision. No service is pre-authorized by pairing or device trust. Persistent per-profile Allow/Ask/Block policy remains a separate follow-up; until that policy store is implemented, each authorization request is decided explicitly and no durable permission is implied.


## Bluetooth per-service authorization policy

The BlueZ Agent1 authorization path now consults a dedicated, shared
`BluetoothServicePermissionController` before presenting an
`AuthorizeService` prompt. Each peer/service pair has one of three decisions:

- **Ask** (default): require a fresh explicit Settings decision for every request.
- **Allow**: accept requests for that exact service on that exact peer during the
  current desktop session.
- **Block**: reject requests for that exact service on that exact peer during the
  current desktop session.

The Shell validates that the peer is still present, paired, and currently
advertises the requested service UUID before changing a rule. The BlueZ Agent1
worker and Shell share the same policy controller, so the decision is enforced
at the D-Bus authorization boundary rather than being a visual preference.
Rules are removed when the corresponding session-local BlueZ object disappears.

**Persistence is intentionally not implemented yet.** BlueZ object paths are
session-local and are not suitable persistent identities. Rules currently reset
with the desktop session; durable preferences require a separately designed,
privacy-reviewed device identity and protected settings store. The Settings UI
controls for choosing these three rules are the next integration step.
