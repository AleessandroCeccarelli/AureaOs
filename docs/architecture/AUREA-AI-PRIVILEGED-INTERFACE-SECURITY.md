<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS AI Privileged Interface Security

**Status:** Security architecture contract. This document defines mandatory boundaries for future implementation. It does not claim that the broker, IPC endpoints, MAC policy or process isolation are already implemented.

## Security objective

Only the OS-managed Aurea Intelligence Host may submit AI-originated requests to privileged AureaOS capability interfaces. No ordinary application, script, user process, provider plugin, remote agent or process that merely claims to be Aurea AI may connect to or impersonate that host.

The operating system, not the client, establishes identity. A process name, executable path, package name, environment variable, command-line argument, desktop entry, shared secret embedded in a binary or self-declared client ID is never sufficient proof of identity.

## Trust boundaries and process roles

1. **Aurea Intelligence Host:** a dedicated, OS-managed service instance. It is the only AI component allowed to connect to the privileged AI-to-system broker.
2. **AI provider adapters:** untrusted, separately isolated workers. They exchange bounded model requests and typed proposals with the host over a private, narrowly scoped channel. They never receive privileged broker sockets, broker credentials, signing keys, system-service handles or unrestricted desktop IPC.
3. **AureaOS Capability Broker:** the reference monitor for AI-originated system requests. It authenticates the host at the transport boundary, resolves grants, validates capability and operation, enforces policy and forwards only typed requests to the authoritative domain owner.
4. **Domain services:** appearance, audio, display, power, network, capture and other services. They own their state and independently validate the broker-authorized operation; they do not accept arbitrary AI/provider requests.
5. **Ordinary applications and scripts:** untrusted by default. They use ordinary public application APIs and user-facing flows, never the privileged AI channel.

There must be no alternate provider-to-domain path and no provider-controlled registration of privileged actions.

## Process identity: OS-attested, not self-asserted

The host identity must be established using OS-controlled service identity and isolation. The implementation must combine:

- a dedicated service identity that ordinary applications and provider workers cannot assume;
- a private Unix-domain IPC endpoint with restrictive ownership and permissions;
- kernel-authenticated peer credentials (for example Linux `SO_PEERCRED`) checked on every accepted connection;
- service-manager-controlled startup and socket ownership, with no user-writable replacement of the privileged endpoint;
- SELinux mandatory access control policy, with a dedicated Aurea Intelligence Host domain and broker domain, enforcing allow-listed communication and denying provider/ordinary-app domains;
- explicit session and user binding so a host instance cannot act across another user's session.

A UID check alone is not sufficient when untrusted code can execute under that same UID. A path check, process name, PID supplied by the client, environment variable, desktop-file identity or possession of a static token is not sufficient. The service identity and SELinux domain must be unavailable to ordinary applications and provider workers.

If the required SELinux policy or isolation is unavailable, the privileged AI endpoint must remain disabled. Do not silently fall back to a weaker identity check.

## Private transport and endpoint protection

- The privileged endpoint is not a network listener. It must be local-only IPC and must not bind TCP, UDP, mDNS or a remotely reachable interface.
- Socket directory and socket node are created by trusted system startup, owned by the broker/service identities, and not writable by ordinary users or applications.
- The broker verifies kernel peer credentials immediately after accept and before parsing or acting on a request.
- It verifies the expected service identity, SELinux security context, active user/session and service instance on every new connection.
- Provider workers do not inherit file descriptors for the privileged socket. The host must close unrelated descriptors and use close-on-exec by default.
- No socket path, descriptor, broker credential or privileged IPC handle is exposed through application APIs, environment variables, logs, command-line arguments or provider configuration.
- Requests are bounded by message size, queue depth, deadlines and per-client rate limits. Malformed, replayed, unknown-version and out-of-policy messages fail closed.

## Capability grants and request authentication

A client identity is not blanket authorization. The broker evaluates each operation against a narrow capability grant.

A grant is bound to:
- the authenticated host service identity and active user/session;
- one stable capability and operation (for example `system.appearance.change`, not generic system access);
- permitted target and value constraints;
- the consent/policy state and grant expiry;
- a revocation generation or equivalent invalidation state.

Where a delegated capability token is needed, it must be minted by the broker or another trusted OS authority only after authorization. Tokens must be short-lived, audience-bound to the intended broker/service, scoped to exact operations and targets, non-transferable where feasible, and protected against replay with request nonces/counters. Signing or MAC keys must be held by a trusted OS service or hardware-backed facility where available; never embed them in Aurea AI, provider binaries, scripts or application packages. The broker must still authenticate the IPC peer and re-check policy at execution time: a token alone never replaces peer authentication or live authorization.

No static universal “Aurea AI code” is to be distributed. A copied code must not grant access.

## Provider isolation

Provider adapters are untrusted even when supplied by AureaOS or signed by a vendor. They must run with:
- no privileged socket access and no inherited privileged file descriptors;
- no access to broker signing keys, system credentials, Wallet, secret service or credential APIs;
- no direct D-Bus/system-service permissions for protected control operations;
- restricted filesystem, process, network and device access according to provider needs;
- bounded input/output IPC to the host, with strict schema validation;
- no ability to add capabilities, alter grants, change SELinux labels or launch privileged helpers.

Remote agents never connect to the local broker. They return data/proposals to the host; the host treats that output as untrusted and submits any permitted operation through the normal authorization flow.

## Defense in depth at domain services

The broker is not the only line of defense. Each domain service must reject direct requests from provider and ordinary application domains. For AI-originated operations, the service accepts only broker-authorized, typed requests over its designated private interface and independently validates target, value, user/session and current policy.

No arbitrary shell command, script, D-Bus method name, filesystem write or raw hardware handle is an accepted system-control operation.

Wallet and credential services remain outside the AI capability catalogue. Their protected data and surfaces remain absolutely excluded as specified by the Visual Awareness privacy boundary.

## Lifecycle, revocation and failure

- Service restart invalidates all prior connections and delegated tokens.
- User logout, session switch, lock where required by the capability, grant revocation or policy change invalidates affected work.
- The broker rechecks authorization immediately before dispatch; queued requests cannot survive revocation.
- A provider crash cannot leave behind a privileged descriptor or grant.
- Authentication or policy uncertainty means deny, close and audit the security event without logging sensitive payloads.
- The host has no fallback to direct domain APIs, shell commands or unrestricted D-Bus when the broker is unavailable.

## Threats this design must resist

- An ordinary app pretending to be Aurea AI by changing its process name or desktop entry.
- A script copying a token or reading a secret from a binary or environment.
- A malicious provider plugin attempting to access the broker directly.
- A remote agent attempting to open a local privileged connection.
- A compromised provider attempting lateral movement into system services.
- Socket replacement, descriptor inheritance, replayed requests and cross-user/session access.
- A compromised or unavailable policy component causing fail-open behavior.

This architecture reduces these attack paths; it does not make a compromised kernel, root account or trusted host process harmless. Root/kernel compromise remains outside the ordinary application threat boundary and must be addressed through platform hardening, secure boot/update and operational controls.

## Implementation sequence

1. Define the dedicated host and broker service identities and SELinux domains; document the trust boundary.
2. Implement the private local IPC endpoint and kernel peer-credential verification.
3. Add SELinux policy that permits only the host domain to connect and denies provider/ordinary-app domains.
4. Implement the broker capability catalogue, grant evaluation, session binding, revocation and audit events.
5. Ensure provider workers cannot inherit or open the privileged endpoint and communicate only through the host's restricted worker protocol.
6. Require domain services to accept AI-originated requests only through broker-authorized typed interfaces.
7. Add adversarial security validation before enabling the endpoint: ordinary app, script, provider worker, remote agent, forged identity, copied token, replay, stale grant, cross-user session, socket replacement and broker restart.
8. Keep the privileged endpoint disabled by default until the full chain is implemented and validated on the target Fedora image.

## Non-negotiable rules

- No static shared secret as the identity of Aurea AI.
- No provider plugin receives privileged system access.
- No network-exposed privileged AI endpoint.
- No trust based only on UID, PID, executable path, process name or client-supplied identity.
- No capability grant implies all other capabilities.
- No fallback path around the broker.
- No fail-open behavior when authentication, SELinux policy or grant state is unavailable.
- The security boundary is implemented by AureaOS and Linux enforcement, not by model instructions.

## Shared API authentication contract

The privileged host identity and resolver contracts live in the dedicated `aurea-intelligence-host` crate, outside the public `aurea-desktop-api` application SDK. The resolver accepts only the unique D-Bus sender extracted from the received message, validates its syntax, obtains credentials through a trusted provider, binds them to the expected active session, and delegates service identity verification to an OS-backed verifier. The opaque authenticated host context has crate-restricted construction, no deserialization path, and cannot be minted by ordinary SDK consumers.

The verifier contract requires process-instance validation (including PID-reuse defense), dedicated service-manager identity/cgroup verification, SELinux-domain verification and session ownership. The crate does not yet query D-Bus, inspect procfs, open pidfds, read SELinux labels or prove that a service is running. Those concrete OS adapters, the daemon, provider isolation and broker wiring remain unimplemented. Therefore this crate is a source-level trust boundary, not yet a runtime security barrier, and no privileged endpoint may be enabled on its strength alone.


## Resolver construction boundary correction

The shared API's host resolver constructor and `resolve` entry point are crate-private. This is deliberate: if ordinary SDK consumers could construct the resolver with their own credential provider and verifier implementations, they could mint a locally simulated authenticated-host context. Publicly implementing a verifier must never be enough to create a trusted identity.

The eventual OS-backed resolver must therefore execute inside the trusted privileged runtime boundary. If the runtime is split into a separate crate, move the host identity type and resolver into that trusted service crate rather than reopening a public constructor in the application SDK. External applications may consume ordinary public capability APIs, but cannot create or mint the privileged host identity.
