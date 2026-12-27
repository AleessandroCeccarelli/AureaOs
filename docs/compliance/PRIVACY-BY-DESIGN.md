<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Privacy by Design and by Default

**Status:** adopted engineering policy. GDPR applicability is determined by the actual processing and territorial scope, not by this document.

## 1. Principles

Where GDPR applies, implement its principles and obligations, including lawfulness, fairness, transparency, purpose limitation, data minimisation, accuracy, storage limitation, integrity/confidentiality and accountability. Apply data protection by design and by default. This policy also establishes these as AureaOS product requirements even where a particular processing operation falls outside GDPR.

## 2. Data inventory before implementation

For each feature that processes data relating to an identified or identifiable person, record:
- data categories and sensitivity;
- purpose and user benefit;
- source and collection trigger;
- controller/processor and provider roles, where relevant;
- local, remote and cross-border processing locations;
- recipients and subprocessors;
- storage location, encryption/access control and retention;
- deletion, export, backup and restore behavior;
- user controls and rights-support path;
- lawful basis and transparency information, where GDPR applies.

Do not collect a field merely because it may be useful later.

## 3. Local-first and minimization

Prefer local processing when it can meet the feature requirement. Keep data on-device by default. Do not upload content, diagnostics, crash dumps, usage events, clipboard data, screenshots, recordings, microphone input, documents or AI context without a specific documented purpose and an understandable user action or other valid basis.

Use pseudonymous or aggregated data only where appropriate; pseudonymized data remains personal data if re-identification is possible. Do not claim anonymization without a defensible assessment.

## 4. User transparency and control

Explain in plain language:
- what data is accessed;
- which app/service accesses it;
- why it is needed;
- whether it remains local or is sent externally;
- provider/recipient and retention where relevant;
- how to deny, stop, revoke or delete it.

Permission prompts must be contextual and must not bundle unrelated purposes. Revocation must be enforced by the resource-owning service. A UI toggle alone is not sufficient.

## 5. Sensitive capabilities

Microphone, camera, screen capture, screen recording, clipboard, location, contacts, files, notifications, credentials, biometric-related data and AI context require narrowly scoped access. Use explicit activation, visible active indicators, bounded sessions and immediate stop/revocation. No ambient recording, silent screen capture, hidden clipboard inspection or background content collection.

Clipboard history, diagnostics and crash reports must have explicit opt-in/retention controls if they store user content or identifiers. Do not include secrets or document contents in routine logs.

## 6. Retention and deletion

Every store must define retention, deletion and backup behavior before it is introduced. Default to the shortest period that supports the feature. Provide user deletion where appropriate and propagate deletion to derived stores/backups according to a documented schedule and legal constraints. Do not retain data indefinitely because cleanup is inconvenient.

## 7. External providers and AI

Before enabling an external provider, document the provider, data categories, purpose, endpoint/region where known, retention terms, subprocessors, security controls and user disclosure. Do not send data to a provider merely because an API key or network connection exists.

AI features must disclose the exact context categories being shared and allow users to review or limit the context. No implicit access to unrelated windows, files, clipboard, microphone or screen. Local and remote inference must be clearly distinguished.

## 8. Data subject rights and governance

If AureaOS or its operator is a controller/processor subject to GDPR, define operational workflows for applicable rights requests, notices, records of processing, processor agreements, breach handling and supervisory-authority cooperation. Assess whether a Data Protection Impact Assessment is required before high-risk processing. Do not promise that the OS itself can satisfy every controller's legal obligations; provide APIs and controls that help application/service operators meet theirs.

## 9. Privacy review gate

A feature involving personal data cannot be considered complete until its data inventory, purpose, lawful-basis assessment (where relevant), minimization, transparency, retention/deletion and external-sharing behavior are documented. Unresolved high-risk processing blocks enabling the feature by default.
