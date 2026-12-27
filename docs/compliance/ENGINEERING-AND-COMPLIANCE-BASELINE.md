<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Engineering and Compliance Baseline

**Status:** adopted. Applies to every path and artifact in this repository.

## 1. Governing rule

Every engineering decision must account for four inseparable qualities:

1. **Security:** protect system integrity, confidentiality, availability and user control.
2. **Privacy:** collect and process only data needed for an explicit, legitimate purpose.
3. **Accessibility:** make system and application functionality perceivable, operable, understandable and robust for users with disabilities.
4. **Legal and product responsibility:** identify applicable obligations arising from the product, its distribution, data processing, supply chain and operating model.

These requirements apply during architecture, implementation, integration, packaging, update, support and retirement. They are not postponed until release.

## 2. Scope

This baseline applies to:
- every Rust crate, service, API, adapter, daemon, process and IPC endpoint;
- compositor, Wayland protocol handling, display/KMS, input, session and device services;
- Shell, Settings, first-party applications, UI toolkit, menus and notifications;
- installation, boot, storage, backup, update, recovery and release tooling;
- network, cloud, AI, telemetry, synchronization and third-party integrations;
- dependencies, generated code, build scripts, packages, images and documentation.

A repository-wide rule is not a requirement to duplicate functionality. The domain owner remains the single authority for its state and behavior; shared policies are exposed through narrow, versioned contracts.

## 3. Architecture and modularity

- Preserve explicit domain ownership and single responsibility.
- Keep source files focused; split by cohesive responsibility rather than accumulating unrelated logic.
- A manager coordinates only its own domain. Higher-level composition roots may sequence domain managers but must not duplicate their policy or internal algorithms.
- Keep security, privacy and accessibility enforcement in the service that owns the protected operation.
- Keep platform-specific code behind narrow adapters; do not leak backend-specific types into technology-independent contracts.
- Do not introduce a dependency, process boundary, IPC protocol, API, language or abstraction without a documented need, threat/security implications, lifecycle and consumer.
- Avoid duplicate registries, policy engines, cryptography, identity authorities and data stores.
- Treat all external input as untrusted, including IPC messages, protocol requests, files, metadata, device descriptors, network responses and imported configuration.
- Use explicit typed errors and deterministic cleanup. Bound resource use and reject invalid state transitions.

## 4. Security baseline

Each component must define:
- assets and security objectives;
- trusted and untrusted actors, inputs and boundaries;
- caller identity and authorization source;
- capabilities and least-privilege requirements;
- input validation, resource limits and abuse controls;
- secret/key ownership and lifecycle, where applicable;
- error, timeout, cancellation, disconnect, hot-unplug and shutdown behavior;
- security-relevant events and evidence, without logging secrets or unnecessary personal data.

Authentication and authorization must be performed by the receiving service using trusted transport/OS identity. Never trust a caller-supplied application name, PID, UID, capability list or resource identifier as proof of identity. Check ownership and generation/liveness before acting on resources. Fail closed for privileged operations when identity, authorization or state cannot be established.

Use maintained cryptographic primitives and explicit key-management boundaries. Do not invent cryptography or persist raw secrets in logs, settings, crash reports or ordinary application storage.

## 5. Privacy baseline

Before processing personal data, identify:
- what data is involved and whether it can identify or relate to a person;
- the purpose and legal basis, where GDPR applies;
- the minimum data needed and less intrusive alternatives;
- where data is processed, stored and transmitted;
- recipients, processors and external providers;
- retention, deletion, backup and recovery behavior;
- user-facing explanation, controls and applicable rights workflows.

No hidden telemetry, ambient capture, background microphone/camera use, arbitrary content inspection or secondary use without a separately justified and transparently disclosed design. Default to local processing and no retention when practical. Remote processing requires explicit disclosure of data categories, destination/provider, purpose and user control.

## 6. Accessibility baseline

Accessibility is a functional requirement for every user-facing surface and workflow. Controls need semantic role, accessible name, state, value, description and keyboard operation. Focus must be visible and predictable. UI scaling, contrast, motion preferences, text alternatives, assistive-technology integration and error communication must be considered at design time.

Do not treat color, iconography, animation, sound, pointer precision or drag-only interaction as the sole means of communicating or operating a feature. Preserve keyboard alternatives and accessible state changes. See the dedicated accessibility policy for detailed requirements.

## 7. Data and resource lifecycle

For every owned resource, document creation, ownership transfer, use, revocation, destruction and failure cleanup. This includes Wayland objects, surfaces, buffers, file descriptors, device handles, sessions, IPC peers, credentials, temporary files, cached data and background jobs.

Use bounded queues, bounded payloads, timeouts where appropriate, backpressure and cancellation. Avoid unbounded history, implicit retention and silent fallback to a less secure path. On disconnect or owner loss, invalidate access before releasing dependent state.

## 8. Dependencies and supply chain

- Prefer maintained upstream dependencies with clear provenance and compatible licenses.
- Pin or constrain versions where reproducibility and protocol compatibility require it.
- Review new dependencies for maintenance, security history, transitive footprint, license and data/network behavior.
- Do not add a dependency solely to avoid understanding an existing platform contract.
- Record third-party notices, licenses, source and modifications as required.
- Treat generated artifacts and build-time downloads as supply-chain inputs.
- Keep secrets out of the repository and build logs.

## 9. User experience and transparency

Users must understand when a capability is active, unavailable, denied or failed. Requests for sensitive capabilities must be contextual and understandable. Revocation must be possible where the capability model permits it. Do not present an unavailable or unimplemented capability as active.

The GUI-first product direction means ordinary user tasks should not require shell commands. Administrative and recovery interfaces must still be understandable and accessible.

## 10. Change requirements

Every substantive change must answer the relevant questions:
- Which domain owns the behavior and state?
- Which trust boundaries and caller identities are involved?
- What data is processed, and why is each field necessary?
- What is the retention/deletion behavior?
- How does a keyboard-only and assistive-technology user complete the workflow?
- What happens on invalid input, denial, timeout, disconnect, resource exhaustion and partial failure?
- Which dependencies, external providers and legal obligations are affected?
- Which documentation and evidence must change?

For a change with no impact in one area, say why it is not applicable rather than silently skipping the consideration.

## 11. Pull request and commit evidence

Before accepting a substantive change, its description or accompanying record must state:
- scope and domain owner;
- implementation status (implemented, partial, planned or unresolved);
- security and privacy impact;
- accessibility impact;
- applicable regulatory screening and unresolved assumptions;
- dependencies and license impact;
- narrowly scoped verification performed and its result;
- known limitations and follow-up work.

Do not claim compliance, security certification, accessibility conformance or release readiness based only on documentation, compilation, tests or a dependency scan. Evidence must match the claim.

## 12. Conflict and escalation

If implementation pressure conflicts with a security, privacy, accessibility or legal requirement, do not silently waive the requirement. Record the conflict, affected scope, risk, temporary mitigation, owner and decision needed. A high-risk unresolved issue blocks the affected feature or release claim.

This baseline supplements existing architecture contracts and project workflow rules. It does not authorize broad test campaigns, unrelated refactors or changes outside the active development block.
