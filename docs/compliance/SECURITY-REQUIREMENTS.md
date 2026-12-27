<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Security Requirements

**Status:** adopted engineering requirements. Detailed implementation status belongs to each component's source-backed architecture document.

## 1. Security objectives

Protect system integrity, user data, credentials, session isolation, device access, update integrity and service availability. Security must be enforced at the owner of each operation, not merely in UI or a central dashboard.

## 2. Threat model required per domain

Each service or capability must document:
- assets and consequences of compromise;
- attacker classes and required access;
- trust boundaries and data-flow entry/exit points;
- authenticated peer identity and authorization policy;
- privileged operations and least-privilege needs;
- denial-of-service/resource exhaustion paths;
- dependencies and external services;
- failure containment, recovery and audit evidence.

Revisit the model when a new IPC endpoint, network path, privilege, provider, data class or process boundary is introduced.

## 3. Identity and authorization

- Derive peer identity from kernel- or transport-authenticated credentials, not caller payloads.
- Bind identity to the active user/session and, when needed, process instance and generation.
- Validate ownership for every referenced object and resource.
- Separate capability declaration from permission grant.
- Authorize every privileged operation at the receiving service.
- Scope grants to the narrowest subject, object, operation and lifetime.
- Support revocation and reject stale identities, generations and disconnected peers.
- Fail closed if identity, authorization or policy state is missing or ambiguous.

## 4. Input and protocol handling

Treat Wayland requests, IPC payloads, D-Bus messages, files, archive entries, device metadata, environment variables, network responses and configuration as untrusted.

Validate lengths, ranges, enum values, ownership, state transitions and version gates. Apply explicit maximum sizes, bounded queues, concurrency limits and timeouts. Avoid integer overflow, path traversal, symlink races, parser ambiguity, decompression bombs and resource amplification. Reject invalid requests with typed errors and protocol-correct failure behavior.

## 5. Memory, concurrency and lifecycle

Rust reduces classes of memory-safety errors but does not eliminate logic, authorization, unsafe-code, FFI or resource-lifecycle vulnerabilities. Keep unsafe blocks minimal, justified and locally documented. Audit FFI ownership and pointer validity.

Every resource must have deterministic creation, transfer, revocation and destruction semantics. Handle client disconnect, device removal, session pause, cancellation, partial initialization, timeout and shutdown. Avoid use-after-revocation and stale-handle confusion. Use generation-bearing identities where numeric identifiers can be reused.

## 6. Secrets and cryptography

Use maintained cryptographic libraries and standard constructions. Do not implement bespoke cryptographic algorithms. Separate key purpose and scope, authenticate encrypted metadata, and define key creation, rotation, backup, revocation and destruction before persistent secrets are introduced. Do not log keys, tokens, credentials or plaintext sensitive payloads.

## 7. Process and platform isolation

Use least privilege and existing Fedora/Linux security mechanisms where appropriate. Evaluate SELinux policy, systemd sandboxing, device permissions, namespaces, seccomp and service account boundaries against the actual threat model. Do not add a private privileged daemon or broad root service merely for convenience. Platform adapters must expose narrow domain operations.

## 8. Supply-chain and build integrity

Track direct and transitive dependencies, license, source provenance and version. Protect release artifacts and update metadata with authenticated signing and rollback/downgrade policy. Generate and retain a software bill of materials appropriate to the release and CRA readiness. Do not claim reproducible or verified builds until the process is demonstrated.

## 9. Security logging

Record only security-relevant metadata needed for detection, diagnosis and accountability. Avoid secrets and unnecessary personal data. Bound log volume and retention. Protect log integrity and access. Document which events are collected, where they are stored and who can read them.

## 10. Secure defaults and recovery

Sensitive capabilities are disabled or unavailable until explicitly authorized. Network listeners, remote access, diagnostics, capture, microphone, camera, clipboard history and AI context sharing must have explicit scope and visible status. Recovery paths must not silently bypass authorization or update verification.

## 11. Verification

Choose verification proportional to risk: focused unit/integration checks, fuzzing of parsers and protocol boundaries, static analysis, dependency review, threat-model review, accessibility checks and hardware testing where relevant. Do not treat any single check as certification. Record exact commit, tool/version, scope, result and limitations.

## 12. Vulnerability handling

Use the private reporting and response process in [SECURITY.md](../../SECURITY.md) and [Vulnerability and Update Policy](VULNERABILITY-AND-UPDATE-POLICY.md). Keep exploit details private until coordinated disclosure. Track affected versions, mitigation, fix, release and user notification.
