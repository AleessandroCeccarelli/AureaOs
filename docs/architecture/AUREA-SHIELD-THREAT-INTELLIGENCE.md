<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Shield — Threat Intelligence Store

- Status: approved architectural direction; feed ingestion, local database and scanning are not yet implemented.
- Date: 2026-12-11.
- Platform: AureaOS Roma, Fedora Linux 45.
- Implementation: Rust for AureaOS-owned components.
- Parent: [Aurea Shield — Active Defense](AUREA-SHIELD-ACTIVE-DEFENSE.md).

## 1. Purpose

Aurea Shield will maintain a local, isolated and automatically refreshed threat-intelligence store. It supplies trusted, versioned indicators to file inspection, application launch checks, download checks and network reputation services.

This is not a directory of executable malware samples. It stores detection data and metadata: signatures, cryptographic hashes, file/certificate indicators, supported YARA-compatible rules, malicious-domain/URL indicators, source provenance, confidence, timestamps, expiry and revocation information.

A known-threat database is one detection input, not proof that a file is safe. Unknown malware, packed samples, fileless attacks, compromised trusted software and behavior-based threats require additional controls.

## 2. Modular ownership

Target boundaries, created only when needed:

- `aurea-shield-intel-api`: Rust contracts for source identity, indicator metadata, database status and lookup results.
- `aurea-shield-intel-store`: local database lifecycle, atomic activation, retention, rollback protection and read-only query interface.
- `aurea-shield-intel-update`: network retrieval, TUF verification, feed-native signature validation, rate limits and scheduling.
- `aurea-shield-scanner`: bounded file-inspection orchestration and typed outcomes; no feed credentials or update policy.
- One adapter per approved feed and format.
- Shell Security Center: source, version, last successful update, database age, coverage limits and administrative actions.

Reuse Aurea Security identity, authorization, audit and crypto contracts, plus AureaUpdate's update infrastructure where the trust model permits. Do not create a second permission broker, identity service, update framework or crypto implementation.

## 3. Local threat-intelligence container

The database is a dedicated system-managed data area, not an ordinary user-writable folder and not one mutable text file.

Requirements:

- Dedicated service ownership; applications get read-only queries through an authorized API, never direct writes.
- Separate staging and active generations.
- Immutable, content-addressed artifacts after verification.
- Manifest containing source, format, version, publication time, expiry, digest, signature status and scanner compatibility.
- Strict bounds on storage, decompression ratio, entry count, record length and parser work.
- Indexes for exact hashes, hash prefixes, domains/URLs, certificates and supported signature formats.
- Per-source provenance and confidence; conflicting indicators retain provenance.
- Atomic activation only after all verification and consistency checks pass.
- Crash-safe recovery to the last verified generation.
- Explicit expiry/revocation; stale data is never displayed as current.
- No live malware samples in the production intelligence store.

Protect it with filesystem ownership, SELinux, service sandboxing and operation-time authorization. Apply encryption at rest according to data classification and the approved Aurea Security key-provider lifecycle; do not claim encryption before that provider exists.

## 4. Trusted automatic updates

Each source is explicitly allow-listed and has its own adapter, format policy, trust root, cadence, expiry rules and failure behavior.

Pipeline:

1. Fetch bounded metadata and artifacts over authenticated TLS.
2. Verify repository metadata using TUF: trusted root roles, threshold signatures where configured, hashes, versions and expiry.
3. Verify feed-native signatures independently when provided.
4. Reject expired, malformed, oversized, replayed, downgraded or untrusted artifacts.
5. Parse in a restricted, resource-bounded worker; all feed bytes are hostile input.
6. Validate schema, record limits, duplicate/conflict rules and scanner compatibility.
7. Build a staged generation without touching the active database.
8. Run integrity checks, then atomically activate.
9. Keep a bounded last-known-good generation. Any recovery rollback raises a security-health event.
10. Audit source, version and outcome without logging private browsing history, file contents or secrets.

A failed update never disables the existing verified database. Security Center reports its age and degraded status. A database beyond its policy-defined maximum age is not described as current. High-risk operations may be restricted by policy; desktop availability must not be silently misrepresented.

Use randomized scheduling/backoff and bandwidth limits. An unauthenticated feed response can never trigger Lockdown or arbitrary system actions.

## 5. Initial feed evaluation

### ClamAV / Cisco Talos

ClamAV distributes malware signatures in digitally signed CVD containers; its documentation identifies Cisco Talos and recommends FreshClam for updates. This is a strong candidate for the first file-signature source.

Before adoption, review CVD signature verification and key rotation, database/engine licensing and redistribution, mirror policy, Fedora 45 packaging, resource requirements, parser/engine attack surface and sandboxing, and compatibility with AureaOS's native-Rust architecture.

A signature format is useful only when a reviewed engine can interpret it correctly. Do not assume a Rust scanner can consume CVD files. No ClamAV engine, FreshClam service or CVD parser is currently integrated.

### URL and domain reputation

Keep URL/domain intelligence separate from file signatures. Google's published terms distinguish non-commercial Safe Browsing API use from commercial Web Risk use. AureaOS must not build a commercial dependency on a non-commercial API. Any provider requires terms, privacy, local-cache/update and fallback review.

Do not upload full URLs, browsing history, document names or file contents by default. Prefer local lookups and privacy-preserving protocols. Any remote confirmation requires separate review and disclosure.

### Additional feeds

YARA, certificate reputation and other curated feeds require documented ownership, provenance, licensing, authenticity, maintenance, false-positive process and operational support. Community feeds remain untrusted input until verified and reviewed.

## 6. Scanner results and limits

The scanner returns structured findings, never shell commands or direct containment actions:

- `CleanAccordingToCurrentDefinitions`: no supported indicator matched; not a guarantee of safety.
- `KnownThreat`: verified indicator matched, with source and signature identifier.
- `Suspicious`: heuristic/behavior evidence needs analysis.
- `Unsupported`: file type, encryption, archive depth or format is outside coverage.
- `Incomplete`: resource/time limit, I/O error or scanner failure prevented a complete check.
- `DatabaseStale`: required intelligence generation is too old for policy.

Every result includes database generation, source provenance, scan scope, limitations and event ID. Unsupported, incomplete, unknown or stale results are never silently converted to Clean.

Scanning is asynchronous, resource-bounded and isolated from compositor/shell. Enforce file-size, recursion, archive-depth, decompression-ratio, CPU, memory and wall-clock limits. Never execute a file to inspect it. Do not follow symlinks or cross mount boundaries unless explicit policy permits it.

## 7. Response and false-positive safety

The scanner cannot kill processes, delete files, quarantine data or activate Lockdown. It sends authenticated typed findings to Aurea Shield Core for correlation and policy evaluation.

- Confirmed malicious file before execution: block the specific open/execute operation and offer quarantine.
- Heuristic-only finding: warn or restrict the specific operation proportionally.
- False positive: preserve provenance, allow authorized review and support signed feed correction/revocation.
- Scanner unavailable or database stale: report degraded protection and apply explicit policy to high-risk operations; never claim a clean scan.

Quarantine is a separate access-controlled, non-executable area. Preserve evidence and original metadata; restore only after authorization and revalidation. Automatic deletion is not the default. A feed match alone never authorizes host-wide Lockdown.

## 8. Privacy and audit

- Local matching is the default.
- Never send file contents, clipboard data, credentials, private keys or full paths to feed providers.
- Do not upload file hashes or URLs automatically unless a separately approved privacy-preserving protocol and user/admin policy permit it.
- Audit updates, verification failures, generation activation, stale status, scan outcomes and authorized quarantine/restore operations.
- Keep events bounded and free of sensitive payloads.
- Expose database health and protection limitations in Security Center.

## 9. Implementation sequence

1. Define source, feed manifest, indicator, generation, update status and scan-result contracts in Rust.
2. Inventory existing AureaUpdate/TUF, security audit, authorization and storage interfaces; reuse them.
3. Review ClamAV CVD format, verification, licensing and native-Rust compatibility; select a source only after review.
4. Implement a read-only local store and deterministic test feed; no network updater yet.
5. Implement a bounded parser and atomic generation activation.
6. Add authenticated automatic updates with TUF and feed-native verification.
7. Add one scanner backend and prove coverage, false-positive handling and resource limits.
8. Connect findings to Shield Core in observe-only mode.
9. Add scoped block/quarantine only after authorization, audit and recovery tests.
10. Add URL reputation only after provider terms and privacy review.

## 10. References

- ClamAV signatures and CVD: https://docs.clamav.net/manual/Signatures.html
- ClamAV CVD update FAQ: https://docs.clamav.net/faq/faq-cvd.html
- ClamAV update management: https://docs.clamav.net/manual/Usage/SignatureManagement.html
- The Update Framework: https://theupdateframework.github.io/specification/latest/
- Google Safe Browsing API terms: https://developers.google.com/safe-browsing/reference/rest
