<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS connectivity security and reliability validation

## Purpose and status

This document defines the validation gate for NetworkManager, BlueZ and future Thunderbolt networking integration. It separates source-level unit tests, isolated D-Bus integration tests and Fedora hardware tests. A test is not considered passed merely because its source has been written.

**Current validation status:** unit-test cases have been added for NetworkManager state classification, Ethernet speed mapping, Wi-Fi signal normalization, bounded status delivery, Bluetooth pairing cancellation isolation, pairing timeout and PIN redaction. These tests are not yet confirmed executed because the latest GitHub Actions run failed before the Rust test jobs. No security audit, live protocol test or physical-link stress test is claimed complete.

## Security invariants

1. Network and Bluetooth provider adapters are the only components allowed to communicate with NetworkManager and BlueZ. Shell and compositor consume typed snapshots; neither performs D-Bus calls.
2. Status snapshots never contain Wi-Fi passphrases, VPN secrets, proxy passwords, MAC addresses, raw SSIDs or durable Bluetooth hardware addresses.
3. Pairing, device trust, connection state and per-service authorization are independent decisions.
4. Unknown devices, stale object paths, expired request IDs, malformed properties and unavailable policy state fail closed for privileged operations.
5. Every mutation is explicit, typed, asynchronous, bounded and correlated with a request ID. A successful D-Bus method return is not proof that the resulting connection state has converged.
6. Provider loss is represented as unavailable, never as a fabricated disconnected/connected state. A recovered provider must publish a fresh authoritative snapshot.
7. Secret material must not appear in Debug output, ordinary logs, desktop snapshots, crash diagnostics or telemetry. Temporary buffers must be cleared on submit, cancel, timeout, peer removal and session shutdown.
8. Queue saturation and consumer loss must be observable; commands and prompts must never be silently discarded or accepted by default.

## Automated unit-test matrix

### NetworkManager and link state

- NetworkManager states below connected-local are not presented as connected.
- Connected-local and later states are classified as an active connection candidate; internet reachability must remain a separate signal.
- Wi-Fi signal values are constrained to 0–100.
- Ethernet negotiated rates map only to known values; unknown rates remain unknown.
- A one-slot status channel never blocks the Shell worker, reports backpressure, and reports a disconnected consumer.
- Provider errors transition to Unavailable; a later successful read must publish a fresh state.
- Repeated identical snapshots are deduplicated; a changed state is published exactly once after the consumer drains the channel.

### BlueZ and Bluetooth security

- Agent1 PIN and passkey decisions must match the requested prompt kind.
- Six-digit passkeys preserve leading zeroes and reject malformed or out-of-range values.
- Queue-full, missing consumer, timeout, Cancel, Release and BlueZ disappearance fail closed.
- Cancellation is scoped to the intended peer; one peer's cancellation cannot approve or cancel another peer's request.
- Expired and consumed request IDs are stale and cannot be answered twice.
- Pairing does not implicitly grant device trust or per-service authorization.
- Service authorization is checked for the exact peer and UUID; unknown services remain Ask/Reject by default.
- PIN/passkey values and display PINs never appear in Debug output or status snapshots.
- The secure input modal consumes all keyboard and pointer input while active; no key, shortcut or click reaches the underlying application.

## Isolated D-Bus integration tests

Use private test buses and mock service implementations; never run destructive tests against the user's live NetworkManager or BlueZ session.

- NetworkManager: service absent at startup, service restart, system-bus disconnect, missing properties, wrong D-Bus types, invalid object paths, device removal during a read, Wi-Fi radio toggle, AP disappearance and wired link flap.
- BlueZ: service absent/restart, adapter hot-unplug, adapter power transition, discovery start/stop races, device removal during pairing, Agent1 registration retry, duplicate callbacks, Cancel/Release races, unsupported capability combinations and malformed service UUID requests.
- Verify that blocking D-Bus calls stay on dedicated workers and that Shell/compositor event loops remain responsive under slow or non-responsive services.
- Verify bounded queue behavior at capacity and during consumer shutdown.
- Verify that stale snapshots are cleared after service loss and not resurrected by late worker results.

## Fedora 45 hardware protocol matrix

### Wi-Fi

- WPA2-Personal (AES/CCMP), WPA3-Personal (SAE), transition mode and open networks.
- Enterprise 802.1X/EAP where supported by the test network: certificate validation, server-name validation, invalid CA, expired certificate and wrong credentials.
- DHCPv4, static IPv4, IPv6 SLAAC, DHCPv6, dual-stack, DNS failure, captive portal and AP roaming.
- Verify that a wrong password, rejected certificate or failed association never becomes a connected state.

### Ethernet

- Carrier up/down, cable removal/reinsert, negotiated 10/100/1000/2500/10000 Mbps where hardware supports it.
- DHCPv4, static IPv4, IPv6, DNS loss, gateway loss, MTU mismatch and repeated link flaps.
- Confirm negotiated speed is informational only and never used as proof of internet reachability.

### Bluetooth

- LE and BR/EDR discovery, PIN/passkey pairing, numeric comparison, Just Works authorization, cancellation, timeout, reconnect and peer power loss.
- Verify A2DP/HFP/HID and other advertised profiles individually; pairing or Trusted must not bypass per-service authorization.
- Verify adapter power-off, rfkill, controller unplug, BlueZ restart and multiple adapters.

### Thunderbolt and USB networking

- Thunderbolt authorization and device trust must be tested separately from network link state.
- Thunderbolt networking is not assumed to be available merely because a Thunderbolt device is attached; validate the Fedora/bolt authorization path and the actual exposed network interface.
- Test USB tethering and USB Ethernet as NetworkManager-managed wired interfaces without special-case trust assumptions.

### Transport and application protocols

- Validate DNS over the configured resolver, IPv4/IPv6 route selection, TCP connection recovery and TLS certificate/hostname/expiry verification.
- VPN protocols (WireGuard, OpenVPN and IKEv2/IPsec) and proxy modes (HTTP(S), SOCKS and PAC) remain separate modules. Do not mark them supported until their NetworkManager plugins, credential handling, route/DNS behavior, disconnect cleanup and kill-switch expectations have dedicated tests.
- No custom TLS, WPA or VPN cryptography is to be implemented by AureaOS; use maintained Fedora/system libraries and their supported protocol implementations.

## Stability and soak tests

- Repeatedly flap Wi-Fi and Ethernet links while monitoring memory, thread count, file descriptors, stale state and UI responsiveness.
- Restart NetworkManager and BlueZ while operations and pairing prompts are pending.
- Saturate command and status queues and verify bounded memory use, explicit Busy outcomes and eventual recovery.
- Run multi-hour connectivity soak tests with roaming, DHCP renewals, DNS changes and simultaneous Bluetooth activity.
- Confirm that provider shutdown does not deadlock Shell shutdown and that no late completion mutates a new session.

## Release gate

A connectivity feature is Ready only after its automated tests pass, isolated D-Bus integration tests pass, Fedora 45 hardware tests pass on supported hardware, failure/recovery paths are observed, and the user-facing state matches the authoritative service state. Hardware-specific cases must be marked Not Applicable with the reason recorded; they must not be silently counted as passed.