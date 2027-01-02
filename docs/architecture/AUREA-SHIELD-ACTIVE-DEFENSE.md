<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Shield — Active Defense and Incident Containment

- Status: technology-independent event, incident, response-planning and protection-preference contracts are implemented in aurea-desktop-api. aurea-security provides a versioned Shield settings-store adapter, a durable bounded security-event journal, a preference/lifecycle controller and a native systemd D-Bus adapter for the packaged ClamAV services, including a bounded ClamD PING readiness check and scan admission/drain coordination. The adapter is not yet composed into a long-running Shield service; the trusted IPC server, normalized event production, policy evaluation, notification and automatic containment are not implemented.
- Threat intelligence: [Aurea Shield — Threat Intelligence Store](AUREA-SHIELD-THREAT-INTELLIGENCE.md) (approved direction; not yet implemented).
- Date: 2026-12-11.
- Platform target: AureaOS Roma, Fedora Linux 45.
- Implementation language: Rust for AureaOS-owned components.
- Parent: [Aurea Security Architecture](AUREA-SECURITY-ARCHITECTURE.md).

## 1. Purpose

Aurea Shield is the proposed system-wide defensive capability for detecting suspicious activity, reducing exposure, containing confirmed threats and informing the authorized user or administrator.

The goal is not to promise that AureaOS is unbreakable. The goal is to make compromise harder, limit the blast radius, preserve evidence and support safe recovery.

"Stealth" must not mean hiding activity from the device owner, administrator or legitimate security tooling. The user-facing product concept is transparent active protection. Emergency containment is called **Lockdown**.

## 2. Non-negotiable safety properties

- Never terminate the whole desktop or power off the machine merely because one heuristic fires.
- Never let an untrusted process trigger arbitrary system-wide shutdown, data destruction or permanent denial of service.
- Prefer the narrowest effective containment target: operation, capability, process, application, user session, service, then host.
- Keep emergency controls and the notification path outside the trust domain of the process being contained.
- Do not destroy evidence. Preserve bounded, access-controlled incident records and relevant audit events.
- Do not expose secrets, document contents, clipboard payloads, credentials or private keys in alerts or telemetry.
- Do not silently downgrade SELinux, sandboxing, encryption or authorization when a control is unavailable.
- Critical-use profiles must define which operations can be interrupted and which require operator confirmation.
- Every automatic response must be attributable, time-bounded where possible, reversible where safe, and recorded.
- The security engine itself must have a small attack surface, strict resource limits and a separately reviewed privilege boundary.

## 2A. User-controlled protection posture

Aurea Shield's additional protection layer is enabled by default on new installations, using the Balanced profile. The user can disable or re-enable this layer and select one of three resource profiles in System Settings:

- **Essential:** reduce additional background work for resource-constrained computers; retain bounded, event-driven protection.
- **Balanced:** default desktop posture, balancing event-driven monitoring and targeted scanning.
- **Advanced:** permit more intensive analysis while retaining hard resource ceilings, cancellation and interactive-workload priority.

These profiles tune Aurea Shield-owned monitoring, correlation and scan scheduling. They must never silently weaken Fedora/Linux baseline controls such as SELinux enforcement, Unix permissions, systemd service sandboxing or kernel-enforced restrictions. The UI must explain this distinction before disabling the additional layer.

The preference contract is technology-independent and defaults to enabled/Balanced. Persistence, authenticated settings changes, service lifecycle transitions and truthful protection-health reporting belong to the trusted platform service, not to the Settings UI. A toggle is not permission to kill services abruptly: disabling must stop new optional work, cancel or safely drain in-flight work, release scanner resources and publish the resulting protection state. Re-enabling must verify service health before reporting the additional layer as active.

Profiles are policy presets, not promises of fixed CPU/RAM/I/O consumption. Concrete budgets must be measured on supported hardware and remain bounded by systemd/cgroup controls. Critical enforcement controls are independent of this preference.

## 2B. Preference persistence and effective runtime state

The technology-independent API exposes `ShieldProtectionSettings` (enabled flag plus Essential/Balanced/Advanced profile) separately from `ShieldProtectionState` (Disabled, Starting, Active, Degraded with a typed reason, or Stopping). Settings are user intent; runtime state is the trusted service's observed result. The UI must never infer Active from a saved enabled flag.

The private `aurea-security` adapter persists the preference through the shared `aurea-storage` backend in a dedicated archive using a versioned, bounded record and a durable write transaction. It does not create a second database or select a filesystem path. Missing records use enabled/Balanced defaults; malformed or unsupported records fail closed and are reported rather than silently overwritten. A failed durable write leaves the in-memory preference unchanged.

The platform now contains two related lifecycle paths that must not be conflated. `ShieldProtectionController` coordinates a durable preference store with an injected `ShieldRuntime` and provides the general reconciliation contract: persist user intent first, activate only when enabled, and report the observed effective state rather than infer it from preferences. The Shell-owned `ShieldServicesManager` is the current session composition: it opens `ShieldPersistence`, derives bounded scan/resource ceilings from the saved Essential/Balanced/Advanced profile, binds the Shield service to the exact session-wide permission broker and waits for its readiness handshake. The service publishes effective transitions through `ShieldProtectionStatusController`; Shell consumes revisions and emits degradation/recovery notifications. When the saved preference is disabled, startup now explicitly drains/keeps scan admission closed, journals `Starting -> Disabled`, and publishes `Disabled` rather than incorrectly reporting `Active`. This correction does not add live preference editing: the Shell manager currently applies the persisted profile at service startup, and no Settings control is yet connected to a safe in-session reconfiguration command. The dedicated Security Center presentation, authorized incident-history read surface, Linux Audit normalized-event ingestion, production trigger authorization and deployment/runtime gates remain outstanding. Baseline Fedora/Linux controls remain independent of Shield preferences.

## 2C. Durable security-event journal

The private `aurea-security` adapter now provides a durable Shield event journal backed by the shared `aurea-storage` archive service. It accepts only normalized `SecurityEvent` values; it does not parse arbitrary log strings or accept raw telemetry payloads.

- A dedicated versioned archive stores typed event identity, timestamp, source, kind, severity, confidence, optional kernel-corroborated process identity and opaque evidence references.
- The journal is a fixed 1,024-event ring. New records atomically replace the corresponding oldest slot; reads return the retained events in chronological order.
- The durable transaction writes the event and next-sequence metadata together. A failed commit or durability barrier marks the writer uncertain and disables further writes until the archive is reopened, preventing sequence reuse after an ambiguous storage outcome.
- The archive verifies integrity on open and rejects malformed metadata or event records. It does not silently reset damaged history.
- The record format intentionally excludes paths, command lines, file contents, credentials, clipboard contents and arbitrary free-form text.

This is the persistence primitive, not yet a complete audit pipeline. Trusted producers still need to authenticate and normalize events before calling the journal; Linux Audit correlation currently emits incomplete batches and those must not be promoted into trusted process events.

The journal exposes a narrow ClamAV verdict adapter: a completed `ThreatDetected` result becomes a `MalwareDetected` event with high severity and confirmed scanner confidence. Clean and incomplete results do not become malware findings. The adapter deliberately records an unknown subject because the scan request's peer is not proof of the process that owns the scanned object. It stores neither the engine signature string nor a path, and it does not invent an evidence reference.

The scan coordinator now offers `new_with_event_recorder`, which accepts a trusted `ScanEventRecorder` and invokes it in the worker after a confirmed threat verdict and before delivering that verdict to the ticket caller. The ordinary `new` constructor remains available without event recording; callers can distinguish this configuration through `audit_recording_healthy()` returning `None`. With a recorder configured, the health query returns `Some(true)` until a journal write fails, then remains `Some(false)` for that coordinator lifetime. The scanner verdict is still returned unchanged when persistence fails: this preserves the finding instead of hiding it, but the trusted execution service must check audit health and must not treat a pre-execution result as sufficient authorization while the required audit path is unhealthy. This is a health signal, not an automatic execution interlock.

The broker now offers `new_with_event_recorder` and accepts a trusted `BrokerEventRecorder`. It records peer-authorization failures and request-level authorization denials as `UnauthorizedCapabilityUse` events from `ApplicationBroker`, with medium severity and high confidence. The subject is intentionally `Unknown`: the current peer credential contract supplies PID/UID/GID but does not bind a verified process start time, so it is not sufficient for a `SubjectIdentity`. No client payload, pathname or arbitrary denial string is persisted. The broker exposes `audit_recording_healthy()`; as with scan findings, a failed journal write lowers this health signal but does not silently rewrite the authorization decision. The service integrating the broker must monitor this state and apply its own fail-closed policy where audit durability is mandatory.



The protection controller now optionally accepts a trusted `ShieldProtectionEventRecorder` through `new_with_event_recorder`. It emits a durable event only when the effective final state changes: `ProtectionEnabled` on activation, `ProtectionDisabled` on successful shutdown, `SecurityServiceDegraded` when activation/shutdown or a required dependency leaves protection degraded, and `SecurityServiceRecovered` when a previously degraded state returns to Active or Disabled. Repeated reconciliation that produces the same state does not create duplicate events. Transitional Starting/Stopping states are not separately journaled; only the resulting effective state is recorded. Events use the ServiceHealth source and SystemService subject and contain no degradation free text. The controller exposes `audit_recording_healthy()`; a journal failure lowers this signal without falsifying the observed runtime state. As with the scanner and broker adapters, the trusted service must enforce any policy that requires audit durability. The legacy constructor remains available without event recording, so this is an opt-in adapter and not yet service-startup wiring.

### Dependency health transition tracking

The private `aurea-security` crate now exposes `ShieldDependencyHealthMonitor`, a bounded state tracker for Scanner, ThreatDatabase and AuditPipeline. Trusted adapters submit normalized states (Healthy, Unavailable, Stale or EventLoss); repeated observations are suppressed and only state changes are recorded. The first Healthy observation establishes a baseline without an event, while an initially unhealthy dependency is recorded immediately. Recovery is recorded only when a previously unhealthy dependency becomes Healthy. The journal maps scanner/database failures to typed event kinds and audit transport loss to `AuditPipelineDegraded`, without persisting diagnostic strings or payloads. A failed journal write lowers the monitor's audit-health signal.

This component is deliberately a transition tracker, not a background polling service. The systemd runtime can share it: activation reports FreshClam timer/database-directory availability and ClamD PING outcomes. The Linux Audit ingestor can also share it: transport errors report Unavailable, increases in the kernel loss counter report EventLoss, and a subsequent successful poll without new loss reports Healthy. These observations are emitted only on transitions. The controller now accepts the same monitor and reconciles its effective state against it. Missing initial observations are treated as unavailable and journaled; an unavailable Audit pipeline or a kernel event-loss observation keeps protection Degraded. The trusted service must call reconcile after new health observations so the user-visible state follows recovery. The controller now treats a failed health-transition journal write as `AuditEventLoss` even when the dependency's last journaled state is unchanged; a missing initial observation is not silently downgraded if its required audit event cannot be persisted. `Active` is published only after runtime activation and the shared monitor both confirm healthy required dependencies; recovery is represented by a transition from `Degraded` back to `Active`, not by a separate transient public state. The monitor remains opt-in through explicit constructors; no daemon composition or periodic service owner is claimed yet. Database freshness is not inferred from directory presence or a successful PING: a policy-backed freshness window and verified database metadata are still required before reporting Stale. The current systemd adapter checks only for the presence of the expected CVD/CLD database files.

The journal is still not wired to Linux Audit normalized events or a long-running Shield service. Retention and read authorization must be exposed through a separately authorized Security Center service before UI integration.

## 3. Threat signals

Detection combines independent evidence. A single weak signal should normally increase observation rather than trigger host-wide Lockdown.

Potential signal classes:

1. **Identity and authorization:** repeated denied privileged requests, spoofed caller identity, invalid service credentials, unexpected grant changes or attempts to bypass the permission broker.
2. **Privilege and process behavior:** unexpected privilege transitions, execution from untrusted writable locations, suspicious child-process trees, unauthorized debugging/injection attempts and unexpected capability use.
3. **Protected data access:** unusual bulk reads, access to credential/key interfaces outside policy, attempts to read another user's protected data, or unexpected access to sensitive stores.
4. **Persistence and integrity:** unauthorized changes to protected executables, service units, security policy, boot configuration, update metadata or trusted application manifests.
5. **Network behavior:** unexpected listeners, unusual outbound destinations or volumes, policy violations and attempts to disable security telemetry.
6. **Security-control health:** SELinux enforcement disabled, audit pipeline unavailable, security service tampering, clock anomalies affecting trust decisions, or failed integrity verification.

Signals must carry source, timestamp, subject identity, confidence, severity and evidence references. They must be bounded and validated as untrusted input. Avoid relying on process names or user-supplied application IDs as identity proof.


## 3A. Operating posture and resource budget

Aurea Shield is not designed as a continuously scanning, full-disk antivirus daemon. Its normal desktop posture is quiet, event-driven and resource-aware, inspired by the protection model and user experience of macOS Gatekeeper/XProtect without claiming identical internals or coverage.

- No default continuous filesystem walk, repeated hashing of unchanged files, or scheduled full-disk scan.
- Prefer checks at security-relevant events: first launch, executable modification/replacement, package installation, download completion and explicit open/execute requests.
- Use small indexed local lookups and bounded, short-lived workers. Do not keep the full scanner engine or all feed data resident in memory without measured need.
- Cache verdicts against stable file identity and content/version metadata; invalidate on content, policy or intelligence-generation changes.
- Re-evaluate only affected cached objects after feed updates, in bounded batches.
- Full scans are explicit, cancellable, low-priority operations; enterprise policy may schedule them with a declared budget.
- Every worker has CPU, memory, I/O, concurrency, file-size, archive-depth, decompression-ratio and wall-clock limits.
- Compositor and interactive applications take priority. Yield under load, low-memory, thermal pressure or battery constraints; resume from checkpoints.
- If a mandatory pre-execution check cannot complete within its budget, return an explicit deferred/incomplete outcome and apply policy. Never relabel it as clean.
- Normal protection is silent. Notify only for a meaningful finding, blocked action or degraded protection; Security Center provides status and incident history.

The small event-ingestion and policy path must itself be measured and bounded. “Invisible” means unobtrusive to the user, not hidden from the device owner or administrator.

## 4. Response levels

| Level | Meaning | Default response |
|---|---|---|
| Observe | Weak or isolated anomaly | Record minimal event, correlate and continue |
| Warn | Credible suspicious activity without confirmed compromise | Persistent warning; offer safe next steps |
| Restrict | High-confidence policy violation or repeated suspicious behavior | Deny the requested operation, revoke affected capability and constrain the process |
| Contain | Confirmed or strongly evidenced compromise of an application/session | Freeze or terminate the affected process when safe, revoke session grants, isolate its data access and block new sensitive operations |
| Lockdown | Host security boundary or privileged security service is compromised | Enter restricted recovery state, stop sensitive services, protect key operations and apply pre-approved network isolation policy |

The policy engine must distinguish confidence from impact. A low-confidence event with high potential impact can require immediate denial of that specific operation while additional evidence is collected; it does not automatically justify taking down the host.

## 5. Lockdown behavior

Lockdown is a controlled state transition, not a panic routine.

Possible actions, selected by a signed and locally enforced policy:
- deny new sensitive operations;
- revoke or suspend affected application and session grants;
- suspend key release and credential-vault operations if their trust boundary is uncertain;
- isolate the affected process or session using OS-enforced controls;
- stop or restart compromised non-critical services from verified binaries;
- restrict network egress or disconnect selected interfaces when the incident policy and operational context permit;
- preserve audit records and collect a bounded forensic snapshot;
- display a trusted, persistent security banner with incident reference, affected scope, time, actions taken and recovery instructions.

Lockdown must not erase files, rotate or destroy keys blindly, wipe the machine, or close all applications as a generic reaction. If the integrity of the notification compositor is uncertain, provide an independent trusted notification path or require an administrator-visible recovery console. Never trust a banner rendered by the suspected compromised application.

## 6. User and operator experience

The notification must distinguish:
- suspicious activity detected;
- an operation blocked;
- an application isolated;
- a session restricted;
- system Lockdown activated.

Never state "someone is stealing your data" unless evidence supports that conclusion. Prefer precise language such as "Aurea Shield blocked an unauthorized attempt to access the credential vault."

The banner must not reveal sensitive paths, usernames, document names, security rules or forensic details to an attacker who may be watching the screen. Detailed incident information belongs in an authenticated Security Center for authorized users and administrators.

Provide an incident identifier, current protection state, timestamp, containment scope and next safe action. A user must not be asked to approve a suspicious operation merely to dismiss the warning.

## 7. Critical environments and policy profiles

AureaOS must support centrally managed policy profiles for education, healthcare, transport and financial environments, without hard-coding assumptions about those sectors.

Profiles must define:
- protected data classes and services;
- permitted applications and capabilities;
- response thresholds and automatic actions;
- network isolation rules;
- operator approval and break-glass procedures;
- audit retention, export and privacy constraints;
- recovery and continuity requirements.

For safety-critical workflows, avoid indiscriminate desktop shutdown or network disconnection. A containment action must consider operational safety and be designed with the organization's security and safety owners. A break-glass path must be strongly authenticated, narrowly scoped, time-limited and audited; it must not become a general bypass.

## 8. Technical architecture

Target modules and current boundaries:

- `aurea-desktop-api/src/security/shield/`: implemented technology-independent contracts for normalized events, source categories, kernel-derived process identity, opaque evidence references, severity, confidence, incident lifecycle and deterministic response proposals. This is a contract layer only; it has no sensors, storage, policy authority or response executor.
- `aurea-security`: cryptographic and isolated ClamAV scanner adapters, a read-only Linux procfs process-identity resolver, and a read-only Linux Audit Netlink multicast source. The Audit source subscribes to AUDIT_NLGRP_READLOG, requires kernel-authorized CAP_AUDIT_READ, parses bounded Netlink framing, rejects datagrams whose Netlink sender port is not the kernel (port ID zero), and surfaces ENOBUFS/possible truncation with a loss counter. A synchronous ingestion coordinator consumes at most one bounded datagram per call, continues past malformed sibling records, reports rejected-record and observed-loss counts, and has no background thread or unbounded queue. It does not change audit rules, take over auditd, authenticate normalized event producers, or authorize responses. A bounded correlator groups ordinary records only when the timestamp/serial appears in the canonical `type=... msg=audit(...)` record header, exposes an exact integer Unix-nanosecond conversion for that timestamp (without floating-point rounding), and assigns a coarse typed classification from the record header (SYSCALL, EXECVE, PATH, CWD, PROCTITLE, AVC, authentication/login, command and configuration-change families, or Other). A separate allowlist parser extracts only decimal `pid`, `ppid`, real/effective UID and GID, `auid` and `syscall` values from SYSCALL records; it tokenizes quoted values safely, rejects duplicate and malformed numeric fields, represents `auid=unset` as absent, and ignores paths, command arguments and unknown fields. These remain kernel-record claims, not authenticated process identity or trusted evidence. `LinuxProcessIdentityResolver::resolve_audit_subject` resolves the reported PID through procfs, verifies any reported real/effective UID/GID against one procfs snapshot bracketed by process start-time reads, and returns only the procfs-derived identity; a mismatch or PID change during collection is rejected. This is not yet a binding between the live process start time and the historical Audit timestamp; the result is corroboration, not event-time proof. `resolve_event_subject` merges only consistent identity fields across sibling SYSCALL records before invoking that resolver; conflicting claims are rejected. It now refuses every currently emitted event because timeout/capacity/record-limit outcomes are explicitly incomplete; partial record groups cannot be promoted to a process subject. Because Linux AUDIT_EOE (1320) has an empty payload and no event identifier, it is treated only as an expiry opportunity and never used to guess which pending event to close. No current path converts these partial groups into trusted SecurityEvent values. The procfs resolver corroborates process metadata but is not an event source.
- `aurea-shield-core`: future event correlation, bounded ingestion, severity/confidence evaluation and deterministic response planning built on the API contracts.
- `aurea-shield-platform`: future Fedora/Linux adapters for audit, process identity, SELinux state, systemd and supported kernel security facilities.
- `aurea-shield-policy`: future signed, versioned policy loading, validation and profile selection.
- `aurea-shield-response`: future narrow, authenticated containment actions with authorization and rollback/recovery contracts.
- Shell Security Center: trusted presentation and administrator workflows; UI never grants itself authority.

Do not create all crates up front. Start with contracts and one real event source, then add a component only when its boundary and consumer are proven.

### Linux enforcement layers

- SELinux enforcing remains the mandatory MAC baseline.
- systemd service sandboxing applies the strongest compatible restrictions per unit, including privilege, filesystem, device, syscall and resource controls.
- seccomp reduces reachable syscall surface for services and applications.
- Landlock adds per-process self-restriction where the running kernel supports the required ABI.
- Linux Audit records security-relevant events; access to audit and tracing data is restricted.
- Kernel tracepoints/eBPF may be an optional, version-gated telemetry source, not a mandatory dependency for boot or basic protection. BTF/internal kernel structure dependence must not become a stable policy interface.
- Secure Boot, measured boot, firmware trust, kernel integrity and update authenticity remain separate platform assurance workstreams.

A missing optional sensor reduces visibility and must be reported. A missing mandatory enforcement control must fail closed for the protected service rather than silently pretending protection is active.

## 9. Anti-abuse and resilience

An attacker may deliberately generate alerts to cause denial of service. Therefore:
- apply per-source rate limits, deduplication and bounded queues;
- separate event ingestion from response execution;
- require corroboration for broad containment;
- use fixed, reviewed response policies rather than executing commands supplied by events;
- authenticate every privileged response request;
- prevent ordinary applications from forging events or clearing incident records;
- protect policy and audit storage from the processes being monitored;
- define safe behavior when the detector, audit pipeline, policy store or notification service is unavailable;
- test CPU, memory, disk and event-flood exhaustion.

The detector must not be able to arbitrarily kill unrelated processes. The response service accepts typed actions and validates scope, policy and caller identity.

## 10. Incident lifecycle

Follow a complete lifecycle: prepare and protect; detect and analyze; contain; eradicate; recover; and learn. Automated containment complements, rather than replaces, authorized incident handlers. This aligns with NIST SP 800-61 Rev. 3 incident-response guidance.

Recovery requires trusted policy and binaries, verification of the affected boundary, credential/key rotation when exposure is plausible, and explicit reauthorization. Do not automatically return to normal merely because the suspicious process exited.

## 11. Implementation roadmap

1. [x] Define event, incident, severity, confidence and response-plan contracts in Rust. Implemented in the technology-independent security API; contracts are not yet wired to a runtime.
2. [x] Add a read-only Linux process identity adapter over procfs, with bounded reads and PID-reuse checks. This is identity corroboration, not an event source.
3. [x] Implement the first narrowly scoped Linux event source: read-only Audit Netlink multicast, bounded framing and explicit observed-loss reporting. Remaining gate: validate CAP_AUDIT_READ deployment, receive behavior and producer provenance on supported Fedora kernels. A bounded correlator groups ordinary records by the shared audit timestamp/serial and emits explicit timeout/capacity/record-limit states. Linux AUDIT_EOE is recognized by its Netlink message type (1320), but its empty payload contains no event identifier; it therefore cannot safely close one of several interleaved pending events. The correlator uses it only as an opportunity to expire inactive groups. It deliberately retains bounded raw payloads for later trusted processing and does not create normalized SecurityEvent values.
4. Reuse existing application identity, permission broker and security audit foundations; do not create a second identity system.
5. Implement read-only health/status collection for SELinux, systemd sandboxing and audit pipeline.
6. [x] Add a bounded synchronous ingestion coordinator: one datagram per poll, bounded by the Netlink datagram limit, malformed sibling records counted and skipped, transport loss surfaced to service health. Remaining: long-running service lifecycle, overload policy, source provenance, event completeness and reliable event-time binding of process start time to the Audit timestamp; the current procfs double-read detects PID changes during lookup and checks effective-ID consistency, but cannot prove historical identity. Subject resolution therefore refuses the incomplete groups emitted by the current correlator. Do not normalize these groups into SecurityEvent until a trustworthy event-completion and event-time identity design exists. EOE must not be used to guess event identity.
7. Implement policy evaluation in observe-only mode; compare detections with known benign workloads.
8. Add a trusted notification contract and Security Center presentation.
9. Implement one reversible containment action for a disposable test process, with operation-time authorization and audit.
10. Add session/application isolation and recovery contracts.
11. Add Lockdown only after threat modeling, administrator policy, anti-abuse testing and critical-workload safety review.
12. Validate on physical hardware and supported Fedora kernels; document detection coverage and blind spots.

## 12. Verification gates and claims

Aurea Shield is not production-ready until it has:
- threat-model and abuse-case review;
- tests for false positives, event floods, detector failure and forged events;
- authorization and revocation tests for every response action;
- proof that alerts and audit records do not leak secrets;
- containment and recovery tests on real processes and sessions;
- compatibility tests across supported kernels and hardware;
- documented detection coverage, blind spots, response latency and operational limits;
- independent security review and incident-response exercises.

No claim of antivirus/EDR equivalence, complete malware detection, attack attribution, or guaranteed prevention may be made without evidence.

## 13. References

- Linux kernel Landlock documentation: https://docs.kernel.org/userspace-api/landlock.html
- Linux kernel Landlock audit and tracing: https://docs.kernel.org/admin-guide/LSM/landlock.html
- systemd execution and sandboxing controls: https://www.freedesktop.org/software/systemd/man/latest/systemd.exec.html
- NIST SP 800-61 Rev. 3, Incident Response Recommendations and Considerations for Cybersecurity Risk Management: https://csrc.nist.gov/pubs/sp/800/61/r3/final
