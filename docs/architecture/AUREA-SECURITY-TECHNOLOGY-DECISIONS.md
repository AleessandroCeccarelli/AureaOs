<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Security — Technology Decisions

- Status: selected direction for the first implementation; hardware/key lifecycle details remain gated by dedicated ADRs and review.
- Date: 2026-12-11.
- Scope: cryptographic primitives, network transport, OS isolation, key protection, update integrity and supply-chain controls.
- Parent architecture: [Aurea Security Architecture](AUREA-SECURITY-ARCHITECTURE.md).

This document records technology choices and their limits. A selected library is not automatically an integrated or production-approved security control. Every dependency must be reviewed against the current lockfile, supported targets, maintenance status, advisories, license, build behavior and actual threat model before adoption.

## 1. Cryptographic design rules

- Use standard, reviewed algorithms and maintained implementations; never invent cryptography or wire protocols.
- Use authenticated encryption (AEAD), not encryption without integrity.
- Separate keys by user, service, data domain and purpose.
- Bind ciphertext to its record identity and format using authenticated associated data (AAD).
- Version every encrypted envelope and support explicit rotation/migration.
- Fail closed on authentication failure, missing keys, unsupported versions or random-number generator failure.
- Never silently downgrade to plaintext.
- Keep secrets out of logs, telemetry, crash reports, command-line arguments and environment variables.
- Zeroization reduces exposure but cannot guarantee removal of compiler copies, swap, crash dumps, DMA or physical-memory remnants.
- Do not expose raw master keys to applications or ordinary service clients.

## 2. At-rest authenticated encryption

### Selected default for application data

**XChaCha20-Poly1305** through the RustCrypto `chacha20poly1305` crate is the preferred initial AEAD for AureaOS-owned application data, subject to the dependency gate below.

Reasons:
- authenticated encryption and integrity are provided together;
- the extended 192-bit nonce makes safe random nonce generation practical at the application-record level;
- pure Rust implementation and an NCC Group audit with no significant findings are documented by the project;
- suitable for portable software encryption without depending on AES hardware acceleration.

Every record uses a fresh nonce from the OS CSPRNG. Nonces are stored with ciphertext and are never reused with the same key. The record's stable ID, service ID, user/profile ID, format version and purpose are encoded as canonical AAD. Authentication failure returns an error and never releases plaintext.

**AES-256-GCM** remains an approved alternative for interoperability or hardware/platform policy requirements. RustCrypto's implementation also documents an NCC Group audit with no significant findings. It requires strict nonce uniqueness and must not be used with ad-hoc nonce allocation.

Neither choice is a blanket FIPS claim. If a regulated/FIPS mode becomes a requirement, it needs a separate validated cryptographic module and deployment policy; merely selecting AES-GCM does not make the product FIPS compliant.

### Key derivation and memory hygiene

- HKDF-SHA-256: derive independent subkeys from high-entropy root material, with explicit domain separation and context binding.
- `zeroize`: clear secret buffers when their lifecycle ends; use zeroizing wrappers where supported.
- OS CSPRNG: obtain key and nonce randomness from the platform cryptographic random source; fail closed if unavailable.
- Argon2id: use only for deriving a key from a user-chosen password/passphrase, with versioned parameters, unique salt and resource limits. It is not a replacement for TPM-backed machine identity or a random master key. Passwords must not be stored.
- Password hashing for login is a separate concern from encryption key derivation; never reuse an encryption key as a password verifier.

Do not expose low-level hash, stream-cipher or "hazmat" primitives as application APIs. Expose purpose-bound high-level operations only.

## 3. Network transport

**Rustls** is the selected Rust TLS implementation for AureaOS-owned network clients and services.

- Require TLS 1.3 by default for new AureaOS service-to-service protocols. Permit TLS 1.2 only where an explicitly documented interoperability requirement exists and with secure cipher-suite policy.
- Validate certificates and host identity; no accept-all verifier, disabled hostname check or insecure development fallback in production.
- Use mutual TLS when both endpoints are managed services with provisioned identities. For connections to public providers, authenticate the server and protect credentials; do not pretend the provider is a mutually authenticated AureaOS peer.
- Select and install the cryptographic provider explicitly. The Rustls project recommends `aws-lc-rs` for its complete feature set and performance, including post-quantum algorithm support. Its native build/backend requirements must be verified for every AureaOS target and reproducible build.
- Do not claim that TLS encrypts data end-to-end beyond the TLS endpoints. A service that terminates TLS can read plaintext. Application-level E2EE is a separate protocol decision for data that must remain opaque to intermediaries.

The TLS provider is a cryptographic implementation dependency, not an embedded foreign-language interpreter or an application-facing bridge. Its native code, build scripts and target support are part of the security review.

## 4. Key protection and hardware

### OS-managed service credentials

Use systemd's credential mechanism as the initial Fedora integration for service-scoped bootstrap secrets where its lifecycle model fits. systemd credentials can use authenticated AES-256-GCM protection with a key derived from TPM2, a host secret, or both. The actual selected mode and boot policy must be explicit and tested.

Never accept a null-key credential for secrets. Do not copy a service credential into a world-readable path or expose it to unrelated units.

### User vault and application data keys

TPM2 is the preferred hardware-backed root-of-trust capability when available, but a TPM alone does not solve user unlock, recovery, multi-user isolation or backup. The design must bind key release to a defined user/session and machine-integrity policy.

The exact key hierarchy, TPM2 sealing policy, user-unlock factor, recovery process, rotation and hardware-absence behavior remain a production gate. No production vault key provider is approved by this document.

A software fallback may be offered only as an explicit, accurately labelled security mode with a documented threat model. No silent downgrade and no claim of hardware protection when TPM2 is absent.

## 5. OS confinement and process isolation

On Fedora, the baseline is:
- SELinux enforcing with explicit least-privilege domain policy for privileged AureaOS services;
- systemd service sandboxing and credential isolation, using applicable controls such as `NoNewPrivileges=`, `ProtectSystem=`, `ProtectHome=`, `PrivateTmp=`, `PrivateDevices=`, `RestrictAddressFamilies=`, `SystemCallFilter=` and resource limits;
- seccomp through systemd/kernel policy for reducing reachable syscalls;
- Landlock as an additional self-restriction layer for applications where supported;
- Unix file ownership/modes and D-Bus peer credentials as supporting controls, never as the only application identity proof.

Controls are defense in depth. Landlock is additive and cannot replace SELinux, systemd isolation or correct authorization. Detect kernel feature availability and apply a documented safe profile; do not silently claim a sandbox that was not installed. For mandatory security boundaries, failure to apply the required policy must prevent the privileged service or workload from starting.

Do not disable SELinux to make AureaOS features work. Missing policy is an integration defect.

## 6. Update and software supply-chain integrity

AureaUpdate must adopt The Update Framework (TUF) model for repository metadata and artifact trust:
- threshold-capable, role-separated root/targets/snapshot/timestamp metadata;
- expiration and rollback/freeze protection;
- signed metadata and target hashes;
- key rotation and root metadata recovery;
- metadata verification before artifact installation;
- staged updates with integrity verification and recovery behavior.

Package signatures alone do not provide all repository freshness and rollback protections. TUF integration is an AureaUpdate workstream and is not implemented by this ADR.

Build supply-chain requirements:
- commit Cargo.lock and use locked builds in CI/release;
- review dependency additions and transitive dependency changes;
- run RustSec advisory checks and license/source policy checks;
- generate an SBOM for release artifacts;
- pin and verify build inputs, avoid unreviewed Git dependencies;
- protect release signing keys separately from build workers;
- document vulnerability response and security update SLAs.

## 7. Dependency gate before production adoption

For each cryptographic or security-critical dependency:
1. verify upstream ownership, maintenance, release cadence and security policy;
2. inspect the exact version, source, transitive graph and enabled features;
3. review advisories and known CVEs;
4. review published audits and their scope/date; an audit is evidence, not a guarantee;
5. verify MSRV and all supported architectures, including the AureaOS build host and live ISO;
6. inspect build scripts, native code, unsafe code and FFI boundaries;
7. verify license compatibility and reproducible build behavior;
8. add known-answer, tamper, malformed-input, nonce, rotation and failure-path tests;
9. record approval and version in the security dependency inventory.

No dependency is added merely to make the architecture diagram look complete.

### Initial AEAD adapter dependency review (2026-12-11)

- `chacha20poly1305` 0.11.0: selected for the XChaCha20-Poly1305 implementation. Upstream documents a pure-Rust implementation, extended 192-bit nonce support and one NCC Group audit with no significant findings. The upstream notes that constant-time behavior on the portable path depends on processor multiplication behavior; target CPU coverage must be included in the platform review. This is evidence, not a guarantee.
- `getrandom` 0.4.4: used directly so nonce generation is fallible and entropy-source errors can be propagated. No panic-based nonce generation or fallback to a predictable source is allowed.
- `zeroize` 1.9.2: currently used only by the test fixture to ensure test key storage is cleared on drop. It is not yet a production key-memory implementation.
- The adapter intentionally does not generate or store master keys. The injected provider owns identity checks, key lifecycle and protected-memory policy. No real platform provider is wired yet.
- The dependency lockfile must be regenerated and reviewed by the project build before this implementation is considered verified.

## 8. First implementation sequence

1. Add the technology-independent security contracts and typed errors to the existing API boundary; do not duplicate application identity or grants. **Implemented on main.**
2. Implement a private Rust AEAD adapter using the selected XChaCha20-Poly1305 crate, with key handles supplied by an injected provider. The adapter must not create, persist or derive master keys itself. **Initial adapter implemented on main** in `Aurea-Platform/aurea-security` using `chacha20poly1305` 0.11.0 and `getrandom` 0.4.4. Nonces are 24 bytes and filled through the operating system random source; entropy failure is returned as an error. The crate is private implementation code, not an application SDK.
3. Add deterministic known-answer and tamper-detection tests, plus envelope version/AAD tests. Keep test keys strictly test-only. **Initial failure-path and tamper tests implemented:** round-trip, fresh random nonce, ciphertext tampering, nonce tampering, record-context substitution, key-scope rejection, malformed envelope/version and unknown key handle. The fixture uses `zeroize` 1.9.2 as a dev-dependency only. A dedicated published known-answer vector and cross-implementation interoperability test remain outstanding.
4. Define the key-provider contract and a separate TPM2/systemd credential integration design. Do not pretend the provider exists before it is wired to a real OS trust source.
5. Integrate encrypted records with Aurea Storage, starting with Clipboard History only after policy and source-lifecycle work is complete.
6. Implement OS identity and SELinux/systemd confinement adapters.
7. Add TLS transport only to services that actually communicate over a network.
8. Add TUF metadata verification to AureaUpdate before production update delivery.

## 9. Explicit non-goals and claims we will not make

- "Unbreakable", "unhackable" or absolute protection claims.
- End-to-end encryption for local IPC where the authorized receiving service must process plaintext.
- FIPS compliance without a validated module and certified deployment configuration.
- TPM protection when the hardware or sealing policy is unavailable.
- Secure deletion guarantees on SSD/flash without backend-specific evidence.
- Memory erasure guarantees beyond the guarantees documented by the zeroization primitive.
- Post-quantum security for the entire OS merely because one TLS provider supports post-quantum algorithms.
- A production security feature based only on a Rust type, unit test, design document or UI toggle.
