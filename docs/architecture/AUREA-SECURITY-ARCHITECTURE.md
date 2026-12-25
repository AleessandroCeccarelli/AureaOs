<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Security Architecture

- Status: approved architectural direction; implementation is incremental.
- Active defense direction: [Aurea Shield — Active Defense and Incident Containment](AUREA-SHIELD-ACTIVE-DEFENSE.md) (initial API contracts and read-only Linux process identity adapter implemented; runtime event collection and response remain future work).
- Threat intelligence: [Aurea Shield — Threat Intelligence Store](AUREA-SHIELD-THREAT-INTELLIGENCE.md) (approved direction; not yet implemented).
- Platform: AureaOS Roma 1.0, Fedora Linux 45.
- Primary implementation language: Rust.
- Public contract source: `Aurea-APIs/aurea-desktop-api`.
- IPC direction: authenticated D-Bus session services for ordinary desktop application APIs; privileged host-to-system channels remain separate and explicitly restricted.
- Security posture: deny by default, least privilege, explicit trust boundaries, operation-time authorization and fail-closed behavior.

## 1. Purpose and scope

Aurea Security is the system-wide security architecture for AureaOS. It is not a second application API, a second permission broker or one monolithic daemon that owns every secret. It coordinates shared contracts and independently maintained security components.

Its purpose is to protect:
- process and application identity;
- access to system capabilities and user data;
- local inter-process communication (IPC);
- data in transit between machines;
- sensitive data stored at rest;
- cryptographic keys and credentials;
- security-relevant events and revocation.

This document defines architecture and implementation boundaries. It does not claim that the listed protections are already running on the live ISO.

## 2. Existing foundations — reuse, do not duplicate

The canonical technology-independent API remains `aurea-desktop-api`. Its `application` module already defines application identity and manifest contracts, capability requests, opaque authenticated caller context, permission broker contracts, deny-by-default policy, grant repository boundary and operation-time authorization orchestration.

The `aurea-intelligence-host` crate separately owns the future trusted Aurea Intelligence host identity boundary. It must not be merged into ordinary application identity.

Aurea Security extends these foundations. It must not create:
- a competing permission broker or application identity type;
- a second public desktop API crate;
- a private authorization system inside each service;
- direct application access to privileged storage, keys or service internals.

The existing in-memory grant repository is a development adapter, not production persistence. D-Bus identity resolution, consent UI, durable grant storage, policy loading and production daemon wiring remain separate implementation work.

## 3. Layered architecture

| Layer | Responsibility | Must not own |
|---|---|---|
| Fedora security substrate | Linux credentials, process isolation, systemd service boundaries, SELinux, D-Bus peer authentication, kernel facilities | Aurea application policy |
| Aurea Security contracts | Stable Rust types, capability vocabulary, crypto/key-provider interfaces and typed errors | OS-specific transport or UI |
| Identity and authorization | Resolve trusted process/application identity; evaluate grants and policy at operation time | Secret payload storage |
| Secure IPC adapters | Bind authenticated peer identity to API requests; validate bounded messages | Independent permission decisions |
| Cryptographic services | Authenticated encryption, key derivation interfaces, random generation and key lifecycle orchestration | Application-specific business logic |
| Storage adapters | Encrypt/decrypt records through approved key interfaces; atomic writes and recovery | Key generation or policy decisions |
| Shell / Settings | Consent, permission inspection, revocation and security status presentation | Authority to fabricate identity or grants |
| Applications | Request narrow capabilities and handle typed outcomes | Direct access to privileged files, master keys or other apps' data |

The public API stays independent of compositor implementation details, GUI toolkits and concrete IPC implementations. Fedora-specific adapters remain behind narrow Rust interfaces.

## 4. Modular source layout

The following is the target ownership map, not a claim that these modules already exist:

- `aurea-desktop-api/src/application/`: canonical application identity, capabilities, grants and broker contracts already present.
- `aurea-desktop-api/src/security/`: trusted service-to-service contracts, including the initial Aurea Shield event/incident/response types, are present.
  - `shield/`: normalized event metadata, severity, detection confidence, process subject identity, opaque evidence references, incident lifecycle and non-executable response proposals. No sensor, policy authority or response executor is implemented.
  - `mod.rs`: narrow module exports; the contracts are not an application-facing SDK.
  - `crypto.rs`: versioned encrypted payload envelope, structured encryption context, deterministic AAD encoding and AEAD provider boundary.
  - `key.rs`: opaque key handles, purpose separation, user/service scopes and key lifecycle provider boundary.
  - `tests.rs`: verifies deterministic AAD and binding to service, scope, record, purpose and schema version.
  - `scan.rs`: event-driven triggers/work classes, validated per-job resource budgets, opaque broker-resolved object handles, typed scan requests/results, bounded signature identifiers and explicit incomplete outcomes. It does not open files, authenticate callers, start scans or enforce OS resource controls.
  - `threat_intelligence.rs`: bounded allow-listed source identifiers and immutable generation metadata with validity-window checks; it does not authenticate manifests, parse feeds or persist generations.
  - `threat_lookup.rs`: exact SHA-256 lookup contract, bounded indicator identifiers, source provenance and distinct Match/NoMatch/Stale/Unavailable outcomes; it does not implement a database query or verify a file digest.
  - `threat_generation.rs`: per-source active/previous/staged generation state, monotonic version promotion and validity rechecks; it is an in-memory lifecycle contract, not durable storage or crash recovery.
  - Identity and authorization continue to reuse the existing `application` module; audit contracts will be introduced when the audit event consumer is defined.
  - No concrete cryptographic implementation, key provider, TPM2 integration or persistent key store is claimed yet.
- `Aurea-Platform/aurea-security/`: private security adapters, ClamAV integration and a read-only Linux procfs process-identity resolver. The procfs adapter bounds reads and checks process start time around UID/GID collection; it is not an authenticated event source. SELinux integration, D-Bus peer identity resolution, key provider integration and service lifecycle remain future work.
- `Aurea-Shell`: consent and Settings UI, with no direct authority over key material.
- Domain services such as Clipboard: enforce their own data classification and call shared security contracts; they do not implement private cryptography or store master keys.

Each file has one responsibility. Public contracts contain no compositor-backend, D-Bus or Fedora-specific types. OS adapters must not leak implementation details into domain APIs. Do not add a new crate until a real dependency boundary and consumer justify it.

## 5. Identity and authorization

1. Derive the peer from the actual incoming transport message, never from an application ID supplied in the payload.
2. Obtain kernel/bus-authenticated UID and PID credentials and resolve the installed application identity from trusted OS metadata.
3. Bind the identity to the active user and session and, where required, the process/application instance.
4. Check declared capability, current policy, grant scope, expiry and revocation for every protected operation.
5. Revalidate long-running operations at safe boundaries; revocation must cancel or stop the operation.
6. If identity, policy, storage or authorization cannot be established, deny the operation.

A manifest declaration is not a grant. A grant ID is not a bearer token. A cached allow decision is not proof of current authorization.

SELinux policy and systemd service isolation are mandatory parts of production integration for privileged services. Process names, executable paths, bus names and static secrets embedded in binaries are not sufficient identity proofs.

## 6. Communication protection

### 6.1 Local IPC

The approved ordinary application-to-desktop transport remains the D-Bus session bus. Each service must:
- authenticate the unique message sender through bus-provided credentials;
- resolve that sender to trusted installed application metadata;
- authorize every protected method at execution time;
- bound message sizes, arrays, strings, concurrency and operation duration;
- validate inputs and reject unknown required fields/methods;
- scope replies and signals to the authenticated owner;
- observe owner loss, session end and service restart;
- support prompt revocation and cancellation.

D-Bus authentication and Unix process isolation protect the local boundary; they do not make every message end-to-end encrypted. Do not add an extra encryption layer to ordinary local IPC without a documented threat model and key establishment design. For especially privileged host-to-system communication, use a distinct endpoint, dedicated service identity, kernel peer authentication and SELinux allow-listing. Never expose that endpoint on the ordinary application session bus.

### 6.2 Network communication

Any service communicating outside the machine must use an authenticated, modern transport with certificate validation and current protocol configuration. Mutual TLS is required where both endpoints are AureaOS-managed services and both identities can be provisioned. Remote provider connections must validate the server and must not expose provider credentials to applications.

Application-level end-to-end encryption is required only where the product's trust model says intermediaries (including AureaOS relays/storage) must not read the payload. It requires authenticated peer identity, key agreement, forward-secrecy considerations, replay protection, rotation and recovery. It is not a universal substitute for local process isolation.

## 7. Data protection and cryptography

### 7.1 Data in transit

Use authenticated encryption and authenticated peer identity. Never design custom ciphers, key exchange, nonce construction or cryptographic protocol formats. Reject unauthenticated or downgraded connections. Secret-bearing operations must not silently fall back to plaintext.

### 7.2 Data at rest

Sensitive persistent data must be encrypted before it reaches durable storage. The owning service classifies data; the key-management component controls key lifecycle; the storage adapter stores ciphertext and non-secret metadata only.

Requirements:
- authenticated encryption with integrity verification;
- unique nonces according to the selected algorithm's requirements;
- domain separation and key purpose separation;
- per-user and per-service isolation;
- key rotation and versioned ciphertext metadata;
- bounded, atomic writes and crash-safe recovery;
- explicit behavior when keys are unavailable or authentication fails;
- no plaintext fallback and no unbounded plaintext cache.

Do not claim secure deletion on flash storage unless the backend and hardware can substantiate it. Clearing an index or deleting a record is not proof that all physical copies are unrecoverable.

### 7.3 Key management

No master key may be hard-coded, committed, logged, copied into application memory or stored beside ciphertext. Applications receive opaque key handles or narrowly scoped cryptographic operations, never system master keys.

The provider design must support:
- OS-protected user key material;
- hardware-backed protection (TPM 2.0) when present and supported;
- a documented software fallback with clearly stated security properties;
- unlock/lock lifecycle tied to user session;
- key rotation, revocation, backup/recovery policy and versioning;
- separation between credential-vault keys and ordinary application-data keys.

The final provider, derivation hierarchy, algorithms and recovery model require a dedicated cryptographic ADR and review before production code is selected. Hardware absence must not cause an insecure silent downgrade. Until this decision is approved, no component may claim AureaOS-managed at-rest encryption.

### 7.4 Cryptographic implementation policy

Use maintained, reviewed Rust cryptographic libraries and platform cryptographic facilities only after dependency, license, maintenance, vulnerability and API review. Keep cryptographic primitives behind one narrow adapter and test vectors. No handwritten cryptography, custom protocol, FFI bridge to an embedded foreign runtime or private algorithm implementation.

## 8. Data classification and service obligations

Every data-owning service must define data classes and retention rules. At minimum:
- Public: no confidentiality requirement, but integrity and authorization still apply.
- General: ordinary user data, protected by normal per-user access controls.
- Sensitive: credentials, passkeys, private keys, payment data, authentication tokens and explicitly classified private content; excluded from general history, logs and telemetry.
- Ephemeral: one-time data that must not be retained after its authorized operation.

Unknown or ambiguous data is handled conservatively. Domain services remain responsible for classification; central policy can tighten restrictions but must not silently downgrade a classification.

Clipboard specifically:
- only explicitly eligible General content may enter history;
- Sensitive and Ephemeral are never persisted;
- history permissions are separate from current clipboard read/write permissions;
- persistence uses Aurea Storage through a private adapter;
- encryption is supplied by approved Aurea Security key/crypto interfaces, not by a clipboard-specific key store;
- live selection remains functional when history is disabled or storage is unavailable.

No AI provider receives clipboard history or other private content unless a separate, explicit user-authorized operation supplies the selected content.

## 9. Audit, diagnostics and incident boundaries

Audit security-relevant decisions: identity resolution failures, grant creation/denial/revocation, privileged operation outcomes, key lifecycle events and service integrity failures.

Audit records must be bounded and must not include clipboard payloads, passwords, tokens, private keys, full file contents, raw authentication challenges or other secret material. Prefer stable event codes, service identity, capability, outcome and coarse timestamps. Protect audit storage from ordinary application modification. Diagnostics must redact secrets by default.

## 10. Threat model and limitations

The architecture aims to reduce risk from:
- malicious or compromised ordinary applications;
- spoofed caller IDs and forged IPC payloads;
- unauthorized access between user applications;
- local eavesdropping or tampering across untrusted network links;
- stolen storage media or copied data files;
- stale grants and operations continuing after revocation;
- accidental secret exposure through logs, previews or telemetry.

It does not by itself protect plaintext from a compromised kernel, a fully compromised privileged service, malicious firmware, physical memory attacks or an already-authorized process that is itself compromised while handling plaintext. Secure Boot, platform integrity, kernel hardening, firmware trust and physical attack resistance require separate system-level work and validation.

## 11. Implementation sequence

1. **Architecture and inventory:** map existing contracts and service boundaries; keep one identity and permission model.
2. **Security contract foundation:** add only the missing algorithm-neutral crypto/key/audit contracts, with typed errors and explicit invariants.
3. **OS identity adapter:** D-Bus peer credentials, trusted application resolver, systemd session binding and SELinux policy.
4. **Production authorization:** durable grant repository, policy loading, consent UI, operation-time checks and session cleanup.
5. **Key-management ADR and provider:** decide cryptographic suite, OS/hardware key source, unlock, rotation and recovery; review before implementation.
6. **Crypto adapter:** XChaCha20-Poly1305 is implemented in the private Rust security crate with OS CSPRNG nonces, authenticated AAD and fail-closed error mapping. The adapter tests cover round-trip, nonce freshness, ciphertext/nonce tampering, record-context binding, key-scope rejection and malformed envelopes. Production key sourcing and OS identity enforcement remain unimplemented.
7. **Service adoption:** Clipboard and Aurea Storage first, then credential, capture, media and AI services according to data sensitivity.
8. **Audit and Settings:** user-visible grant inspection/revocation and secret-free audit.
9. **Verification:** threat-model review, dependency audit, fuzzing of parsers/protocol boundaries, concurrency/revocation tests, recovery tests, hardware-backed tests and physical ISO validation.

Every phase must be documented and tested before the next security boundary relies on it. A contract or test fixture is not a production security control.

## 12. Non-negotiable engineering rules

- Work only on `main`; no parallel feature branches.
- Rust is the native AureaOS implementation language. Do not embed foreign interpreters or create foreign-runtime bridges.
- One file, one responsibility; no duplicate service or API ownership.
- Default deny and fail closed at privileged boundaries.
- Never trust caller-supplied identity, manifest claims or cached authorization.
- Never log secret payloads or key material.
- Never silently downgrade encryption or persist plaintext after crypto failure.
- Keep live system functionality available where safe when optional persistence is unavailable.
- Do not claim a protection is implemented until its real runtime path and failure behavior are verified.

## 13. Technology decisions

Concrete technology choices and their adoption gates are recorded separately in [Aurea Security — Technology Decisions](AUREA-SECURITY-TECHNOLOGY-DECISIONS.md). That record covers authenticated encryption, key derivation and memory hygiene, TLS, TPM2/systemd credentials, SELinux/systemd/seccomp/Landlock confinement, TUF update integrity and supply-chain review. It explicitly distinguishes selected direction from production integration and lists claims AureaOS must not make without evidence.
