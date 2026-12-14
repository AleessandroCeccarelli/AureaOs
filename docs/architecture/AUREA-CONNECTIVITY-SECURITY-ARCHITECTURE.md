<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS connectivity and security architecture

## Product rule

All connectivity configuration lives in the single native System Settings application. Network, Wi-Fi, Ethernet, Proxy, VPN and Bluetooth are modules within their existing categories. No standalone network utility or Bluetooth pairing window may establish a competing configuration surface.

The Shell owns user intent and confirmation. Platform providers own NetworkManager and BlueZ integration. The compositor renders state and input only; it never handles credentials, private keys, D-Bus calls or network configuration.

## Architecture boundaries

- **Human Interfaces:** symbols, typography, localization, accessible prompts and visual tokens.
- **System Settings:** Wi-Fi/Ethernet, proxy, VPN and Bluetooth pages; credential prompts; trust and authorization decisions.
- **Shell domain models:** sanitized network/device state, pending operations, errors and user decisions. Secrets are not stored in ordinary desktop state.
- **aurea-system-status:** provider adapters and asynchronous command workers. Each domain has its own module and typed request/result model.
- **NetworkManager:** authoritative network configuration, Wi-Fi scanning/association, IP configuration, proxy integration and VPN lifecycle through its supported D-Bus API and plugins.
- **BlueZ:** Bluetooth controller, discovery, pairing, device and service authorization through its D-Bus API.
- **Aurea Wallet:** authoritative user-facing credential manager and Secure Vault for saved Wi-Fi secrets and supported network credentials. Users can inspect and delete saved connectivity entries from Wallet.
- **Secret Agent / Credential Broker:** narrow authenticated bridge between Wallet and NetworkManager/BlueZ. It releases only the requested secret or consent decision after Wallet authorization; it never exposes the vault database or master keys.
- **BlueZ bond storage:** BlueZ remains the cryptographic owner of Bluetooth link/bond keys. Wallet holds the user-facing device credential record and coordinates forget/removal; raw bond keys are never copied into Wallet.
- **Other secrets:** VPN credentials, proxy authentication and EAP private-key passphrases are stored in Wallet's Secure Vault. Never place secrets in logs, Dock snapshots, ordinary settings JSON, command-line arguments or crash diagnostics.

A provider must degrade independently. A missing optional VPN plugin must not disable Wi-Fi or prevent session startup.

## Bluetooth security

### Pairing policy

Use the strongest authenticated pairing method supported by both peers and their actual I/O capabilities:

1. **LE Secure Connections / Secure Connections** where both peers support it.
2. **Numeric Comparison** with explicit matching-number confirmation when both peers can display and confirm.
3. **Passkey Entry** when one peer displays and the other can enter a passkey.
4. **Out-of-Band (OOB)** only when a real, authenticated OOB channel is available and the platform/peer supports it.
5. **Legacy PIN** only for devices that require legacy pairing; make the weaker compatibility path visible and never silently downgrade a failed secure pairing.
6. **Just Works** is unauthenticated against active man-in-the-middle attacks. Do not describe it as authenticated or equivalent to Numeric Comparison. Require an explicit, contextual user approval for incoming requests when BlueZ exposes an authorization decision; show a clear security warning and allow rejection.

Agent1 must implement the full lifecycle needed by BlueZ: PIN/passkey requests, passkey display updates, numeric confirmation, incoming authorization, service authorization, cancellation and release. Requests are asynchronous and must remain pending until the user decides or BlueZ cancels them. Never auto-confirm a passkey, auto-authorize an unknown peer, or mark a device trusted merely because pairing succeeded.

### Device trust and privacy

- Pairing, connection, trust and service authorization are separate states.
- Trust is opt-in and revocable; newly paired devices are not automatically trusted.
- Authorize sensitive profiles/services individually where BlueZ requests it.
- Show a human-readable device name and available identity context; do not expose Bluetooth addresses in Dock or general logs.
- Provide forget/remove, disconnect, block/reject and discovery timeout controls.
- Limit discoverability to a short user-requested window; turn it off automatically when the window expires.
- Keep discovery and pairing requests rate-limited and cancellable.
- Prefer LE Secure Connections and authenticated modes where available; expose negotiated security information only when the platform can report it reliably.

## Wi-Fi and Ethernet security

NetworkManager is the Fedora system integration boundary. AureaOS must not implement its own WPA supplicant, cryptographic handshake or private Wi-Fi stack.

### Authentication and encryption policy

- Prefer **WPA3-Personal (SAE)** when supported by both access point and adapter.
- Support **WPA3-Enterprise / 802.1X**, including certificate-based EAP-TLS and other methods exposed by NetworkManager and installed EAP support.
- Support **WPA3 Enterprise 192-bit mode** only when hardware, access point and EAP stack all advertise compatibility.
- Support **OWE Enhanced Open** for compatible open networks; distinguish encrypted OWE from genuinely open legacy networks in the UI.
- Support WPA2-Personal/Enterprise for compatibility, but identify it as a fallback. Never silently downgrade a saved WPA3 profile after authentication failure.
- Respect Protected Management Frames (802.11w/PMF) requirements and capabilities. Require them for modes where the standard and NetworkManager require them.
- WPS/PIN onboarding must not be the default path; do not expose insecure WPS PIN flows as a preferred connection method.
- Use per-network randomized MAC addresses where supported and appropriate, with a clear per-network privacy setting and compatibility exception.
- Credentials and EAP private material go through the system secret agent/keyring. Never return secrets in scan results or status snapshots.

### Discovery and connection behavior

- Scan results are ephemeral and sanitized. Do not persist nearby network history unless the user explicitly saves a network.
- Display security type, signal quality, band and supported capabilities only when the driver reports them.
- Wi-Fi 6/6E/7, 2.4/5/6 GHz, multi-link operation and advanced radio features are capability-driven. Do not claim support based on OS branding; the adapter, firmware, kernel and access point must support each feature.
- Provide explicit connect, disconnect, forget, autoconnect and metered-network controls.
- Network state must distinguish unavailable, disabled, scanning, connecting, connected, limited/local-only and failed when NetworkManager exposes those states.
- Ethernet settings include link state, negotiated speed, IPv4/IPv6 method, DNS and routes, with safe defaults and validation.

## Proxy architecture

Proxy is a first-class module inside Settings → Network, independent from VPN.

Support NetworkManager's system proxy integration where available and a desktop-session proxy policy for applications that consume desktop proxy settings:

- Direct/no proxy.
- Manual HTTP, HTTPS and SOCKS proxy endpoints.
- Automatic configuration URL (PAC) with explicit enable/disable and validation.
- Per-scheme endpoints and a bypass list for localhost, link-local and user-defined domains/CIDRs.
- Authenticated proxy credentials through the secret agent/keyring; never store them in plain settings files.
- Clear status showing whether the proxy applies system-wide, to the desktop session, or only to applications that honor the relevant settings API.

Do not claim transparent system-wide proxying for applications that ignore the desktop/system proxy contract. PAC files and proxy endpoints are untrusted configuration: validate schemes, reject malformed endpoints and avoid logging credentials or full authenticated URLs.

## VPN architecture

VPN is a first-class module in Settings → Network and is managed through NetworkManager and maintained backend plugins. AureaOS does not implement cryptographic tunnel protocols itself.

Initial protocol targets:

- **WireGuard:** native NetworkManager support; prefer for modern, lean tunnel profiles.
- **OpenVPN:** via the maintained NetworkManager OpenVPN plugin.
- **IPsec/IKEv2:** via a maintained NetworkManager backend such as strongSwan/libreswan, based on Fedora package availability and maintenance.
- Additional protocols only after a maintenance, security and packaging review. Do not ship abandoned plugins merely to increase the protocol list.

Required user-facing controls:

- Import/create/edit/delete profiles; validate imports before saving.
- Connect/disconnect and show clear state, endpoint, assigned routes and DNS status.
- Auto-connect on selected networks and optional connect-before-login only if the session/security model supports it.
- Explicit full-tunnel vs split-tunnel policy; explain which traffic bypasses the tunnel.
- DNS routing through the VPN when configured, with leak protection and clear failure state.
- Optional kill switch / block traffic outside the VPN. It must be enforced below application UI (firewall/routing policy), fail closed when enabled, and be tested for boot, reconnect, suspend/resume and daemon failure.
- Credential and private-key storage through the secret agent/keyring. Private keys must never be shown again after import unless the user explicitly exports them.
- Certificate validation and expiry warnings; no accept-all or disable-verification shortcuts.
- Avoid exposing endpoint credentials, private keys, preshared keys or full secret-bearing configuration in logs, diagnostics or clipboard history.

A VPN connected indicator alone is insufficient: the service must report tunnel state, routing policy and DNS policy separately.

## API and module boundaries

Keep independent modules and typed models, for example:

- `network/wifi`: scan records, security capabilities, saved profile references and Wi-Fi actions.
- `network/ethernet`: link state and wired profile configuration.
- `network/proxy`: proxy mode, endpoint validation, PAC and bypass rules.
- `network/vpn`: provider capabilities, profile metadata, state, routes, DNS and kill-switch policy.
- `bluetooth/inventory`: adapter/device snapshots.
- `bluetooth/pairing`: Agent1 requests, user decisions, cancellation and lifecycle.
- `bluetooth/control`: radio, discovery, connection and device removal.
- `secrets`: secret-agent/keyring bridge and secret references; never raw secrets in general state.

Every command is asynchronous, bounded, cancellable where the platform allows, correlated by request ID and completed with a typed result. Validate that referenced devices/profiles still exist before dispatch. A successful D-Bus method return is not proof that the requested state has converged; refresh authoritative state and show the actual result.

## Settings registry

The Network category is split into stable modules: `network`, `network-wifi`, `network-ethernet`, `network-proxy`, and `network-vpn`.

Bluetooth & Devices is split into `bluetooth-devices`, `bluetooth-pairing`, and `bluetooth-discovery`. These are pages/modules inside the same Settings window, not separate applications.

## Implementation order

1. Preserve the existing read-only NetworkManager status adapter; add typed Wi-Fi scan and connection models/actions.
2. BlueZ Agent1 broker, D-Bus interface, default-agent registration and explicit PairDevice action are now in place. Next, connect Settings prompt presentation/decisions and validate capability-aware pairing and service authorization on Fedora hardware.
3. Add Ethernet profile management and network credential handling through the secret agent.
4. Add proxy modes, PAC validation, authentication and bypass rules.
5. Add VPN profile management, starting with WireGuard, then maintained OpenVPN and IKEv2 backends.
6. Add full-tunnel/split-tunnel controls, DNS policy and optional fail-closed kill switch.
7. Complete audit of secret handling, lifecycle, permission boundaries, recovery and hardware compatibility.

## Bluetooth Agent1 implementation status

Implemented in `aurea-system-status`:

- Typed, bounded pairing broker with request IDs, timeout, validation and fail-closed behavior.
- BlueZ Agent1 D-Bus interface for PIN/passkey requests, passkey display, numeric confirmation, incoming authorization, service authorization, Cancel and Release.
- AgentManager1 registration and default-agent request on a dedicated worker, with retry when BlueZ is not yet available and unregister on session shutdown.
- Explicit asynchronous `PairDevice` operation; pairing is not conflated with connecting and does not automatically grant trust.
- Shell APIs to retrieve pending prompts, submit explicit decisions and cancel peer requests.

Still pending: a complete Settings confirmation surface, handling of all adapter I/O capability combinations, OOB pairing where a real authenticated OOB transport exists, and physical Fedora validation. Do not mark Bluetooth pairing Ready until those steps are complete.

## Security and validation gates

Do not mark a module Ready until it has been built and tested on the Fedora target. Test WPA3/SAE, WPA2 fallback, OWE, 802.1X certificate failures, roaming, radio toggles, service restart and secret-agent cancellation. Test Bluetooth Numeric Comparison, passkey entry, OOB where available, legacy-only devices, Just Works warnings, rejected requests, cancellation, service authorization and adapter removal.

For VPN and proxy test DNS leaks, IPv4/IPv6 behavior, split routes, captive portals, reconnect, suspend/resume, kill-switch fail-closed behavior, invalid PAC files, proxy authentication failure and credential redaction. Hardware-dependent capabilities must be detected at runtime; unsupported features must be hidden or explicitly marked unavailable.

No feature may be called secure merely because a protocol name is present. Security depends on negotiated mode, peer capability, certificate validation, platform support and tested failure behavior.


## Wallet integration and credential lifecycle

Aurea Wallet is the user-facing authority for saved Wi-Fi and supported connectivity secrets. It provides a dedicated Connectivity collection with Wi-Fi and Bluetooth entries, reveal/copy controls subject to reauthentication, individual and bulk deletion, and clear pending/error states. System Settings remains the place to configure and operate networks and devices; Wallet is the place to inspect and manage saved credentials.

NetworkManager remains the owner of network profiles and active connection state. A Wallet-backed Secret Agent supplies requested Wi-Fi/EAP secrets through authenticated, narrowly scoped requests. A user may choose save, use once, update or forget. The integration must avoid a second independently managed password store and must verify profile/credential deletion with NetworkManager.

BlueZ remains the owner of Bluetooth pairing and link keys in its protected system storage. Wallet must not copy/export those keys. Wallet stores a protected user-facing pairing record/reference; a forget action goes through the authorized broker to BlueZ, and the Wallet entry is removed only after BlueZ confirms the bond is gone. Pairing/trust/connection remain distinct states.

VPN and proxy credentials, including private-key passphrases and proxy authentication, also belong in the Wallet Secure Vault. NetworkManager plugins receive only the secrets required for their specific operation. A locked Wallet blocks reveal and new secret retrieval; existing connections may continue according to session policy. See [Aurea Wallet](AUREA-WALLET.md) for the credential-management contract.
