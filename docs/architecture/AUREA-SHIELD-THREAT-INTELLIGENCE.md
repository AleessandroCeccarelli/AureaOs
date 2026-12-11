<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Shield — Threat Intelligence Store

- Status: approved architectural direction; initial source/generation metadata and scan-budget contracts exist. Feed ingestion, persistent generation manager, local database and scanning are not yet implemented.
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

- `aurea-shield-intel-api`: Rust contracts for source identity, indicator metadata, database status and lookup results. Initial `ThreatIntelSourceId` and `ThreatIntelGeneration` metadata contracts are implemented in `Aurea-APIs/aurea-desktop-api/src/security/threat_intelligence.rs`; they validate bounded source identifiers, non-zero versions and validity windows. `threat_lookup.rs` adds exact SHA-256 lookup, bounded indicator identifiers, source provenance and distinct Match, NoMatch, Stale and Unavailable outcomes. These contracts do not authenticate manifests, verify file hashes, query a database or prove a generation is trusted. `threat_generation.rs` adds a per-source lifecycle state model: one active generation, one previous generation and one staged candidate; it enforces source consistency, currently-valid candidates, monotonic version promotion and expiry revalidation at activation. The model is in-memory only; durable atomic activation and crash recovery must be implemented by a manager using Aurea Storage transactions.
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
- Separate staging and active generations. The current lifecycle contract models one staged candidate, one active generation and one previous generation per source; production retention policy and durable snapshots remain the store manager's responsibility.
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

## 3A. Persistent generation protocol

The production store will use the backend-neutral `aurea-storage` contracts and the approved private backend adapter. The current repository contains the storage API only; no concrete backend is approved for production until the release gate in [AureaOS Storage Architecture](AUREAOS-STORAGE-ARCHITECTURE.md) is satisfied. In particular, do not add a direct database dependency to Shield.

The generation manager must use immutable generation records and a small per-source state record. Its logical state contains the active generation identifier, the previous known-good generation identifier and, when an update is in progress, one staged generation identifier. The source identifier and generation version form a domain key; the on-disk encoding remains owned by the private store adapter and must be explicitly versioned.

Required protocol:

1. Acquire the single-writer ownership for the source through the storage service. Do not rely on concurrent writers racing on a mutable pointer.
2. Write staged generation records using bounded record values and the archive's configured limits. A partially written stage is never visible as active.
3. Validate record count, canonical keys, duplicate/conflict rules and the complete content digest by reading back the staged data. Metadata construction alone is not verification.
4. Commit a staged-complete marker only after all records and the manifest have passed validation. A crash before this marker leaves an incomplete stage that recovery must ignore and later clean up under policy.
5. Activate by changing the per-source active/previous pointers in one `Durable` storage transaction. The old active generation becomes previous in the same commit; never delete it before the pointer switch is durably committed.
6. On startup, read the committed state, verify archive integrity and revalidate the referenced immutable generation. If the active reference is invalid, report degraded/unavailable and attempt the last verified previous generation only under explicit rollback policy. Never silently create an empty store or label unverified data current.
7. Retain at most the active and one previous verified generation per source. Remove obsolete records only after successful activation and only when no committed pointer references them.

A multi-transaction stage is intentionally allowed because feed generations may exceed a single record or transaction budget. Visibility is controlled by the final state-pointer transaction, not by assuming the entire feed fits in one transaction. The storage backend must guarantee that a successful `Durable` commit survives the documented crash/power-loss model; that guarantee must be demonstrated by backend tests before this protocol is production-ready.

### Persistence and trust gates

The current `ThreatIntelGeneration` constructor validates metadata consistency and time bounds; it does not authenticate a publisher, verify a manifest signature or prove that stored records match the declared digest. The in-memory `ThreatIntelGenerationSet` is a lifecycle model, not an authorization boundary. Production activation must accept only a generation produced by a separately reviewed verification pipeline with an unforgeable in-process verification result. Ordinary applications and untrusted feed parsers must not be able to manufacture that result.

Before implementing the manager, define the verifier boundary and its trust-root lifecycle (including root rotation, revocation, threshold policy, expiry and rollback protection). The manager must not infer verification from a boolean supplied by a caller or from a public metadata constructor.

The storage contracts also need a reviewed single-writer ownership mechanism and a documented durable-commit/recovery guarantee from the concrete backend. Until both the verification boundary and backend release gate exist, the protocol above is a design contract only; no production generation may be activated or described as durably protected.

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

Scanning is asynchronous, resource-bounded and isolated from compositor/shell. Initial `ScanTrigger`, `ScanWorkClass` and `ScanResourceBudget` contracts are implemented in `Aurea-APIs/aurea-desktop-api/src/security/scan.rs`. They describe policy-supplied ceilings but do not schedule jobs or enforce limits. Enforce file-size, recursion, archive-depth, decompression-ratio, CPU, memory and wall-clock limits. Never execute a file to inspect it. Do not follow symlinks or cross mount boundaries unless explicit policy permits it.


## 6A. Operating model — quiet, event-driven protection

Aurea Shield is not a traditional always-on full-disk antivirus scanner. Its default desktop operating mode is **event-driven, on-access and resource-aware**, inspired by the user experience of macOS XProtect/Gatekeeper. The comparison is about the protection model and user experience, not a claim of identical implementation or detection coverage.

Default behavior:

- Do not continuously walk the filesystem or repeatedly hash unchanged files.
- Do not run scheduled full-disk scans by default.
- Do not keep a large scanning engine or full intelligence database resident in RAM.
- Do not run expensive behavioral analysis continuously on every process.
- Keep the small policy/decision path dormant or event-driven; start bounded workers only for concrete events.
- Use the local indexed intelligence store for fast lookups. Memory-map or load only bounded index pages/segments when justified by measured performance; release transient buffers after use.
- Cache verdicts by stable file identity plus content/version metadata, not path alone. Invalidate on content change, replacement, signature database generation change, or relevant policy update.
- Use file provenance and trusted package/signature metadata to prioritize checks, without treating a valid publisher signature as proof that software is harmless.
- On first launch, changed executable, newly downloaded executable, newly installed package, or an explicit open/execute request, perform a bounded check before allowing execution where the platform integration can enforce it.
- When intelligence definitions update, re-evaluate only affected cached objects or high-risk known locations using bounded batches; never launch an unbounded whole-disk scan.
- Keep periodic work limited to small metadata refresh and security-health checks. Full scans are explicit user/admin operations, optional, cancellable, scheduled only by policy, and automatically yield to interactive workloads.

### Resource policy

Every worker must have explicit limits for CPU time, memory, I/O throughput, file size, archive depth, decompression ratio, concurrency and wall-clock duration.

- Interactive applications and compositor always take priority over background intelligence work.
- Use low-priority scheduling and I/O controls supported by the platform; do not assume one Linux scheduler feature exists on every supported kernel.
- On battery, thermal pressure, low-memory conditions or older/low-resource hardware, reduce concurrency and defer non-urgent work.
- When the system is busy, pause or yield promptly; resume from a durable cursor/checkpoint rather than restarting large jobs.
- A single event must not spawn unbounded workers. Apply deduplication, per-source queues and global concurrency caps.
- Keep the local lookup path small and predictable. If a scan exceeds its budget, return Incomplete/Deferred, not Clean.
- Security-critical launch checks may not be silently skipped due to resource pressure. If a mandatory check cannot complete, the policy must make an explicit decision (for example, block an untrusted executable or ask for an authorized override); it must not pretend the check succeeded.

### User experience

Normal protection is silent. The user sees a notification only when an action is blocked, a credible threat is found, the database is stale beyond policy, or protection is degraded. Security Center can show status and history, but there is no requirement for a permanently visible antivirus window or tray animation.

The user and administrator can request an on-demand scan. Such a scan is visible, cancellable and resource-throttled. Managed environments may define stricter schedules, but those policies must disclose their resource budget and must not silently override safety-critical interactive workloads.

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

1. Define source, feed manifest, indicator, generation, update status and scan-result contracts in Rust. Initial source/generation metadata, exact SHA-256 lookup outcomes, per-source generation lifecycle transitions, event-trigger and resource-budget contracts are now present in `aurea-desktop-api/src/security/`; feed verification, persistent generation management, database access and scanning remain future work.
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
