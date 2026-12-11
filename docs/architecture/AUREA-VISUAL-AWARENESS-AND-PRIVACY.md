<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Visual Awareness and AI Privacy Boundary

**Status:** Approved architectural direction. This document defines future contracts and security requirements; it does not claim that multi-monitor AI awareness or protected-surface enforcement is implemented.

## Product goal

Aurea AI should understand the user's active visual workspace, not merely respond to screenshots manually attached to a prompt. When the user enables Visual Awareness, Aurea AI may understand the content and arrangement of all authorized connected monitors, correlate relevant visible context across displays and assist with the task currently in progress.

The experience must be useful, predictable and transparent. The user must know when visual awareness is active, which displays are included, what context may be shared with a remote provider, and how to pause or stop it immediately.

Visual awareness is a system capability owned by AureaOS, not a feature implemented independently by each AI provider.

## Multi-monitor model

The service must support:

- enumeration of connected displays and their stable session-scoped identities;
- user selection of all displays or a subset;
- topology changes, hotplug and unplug without stale frame reuse;
- current display bounds, scale, orientation and coordinate transforms;
- bounded capture cadence and latest-frame semantics;
- active-window and accessibility metadata where the user has authorized it;
- cross-monitor context that preserves which display and window each observation came from;
- immediate pause, stop and revocation;
- lock-screen, session-switch and user-switch transitions that terminate or suspend capture.

Aurea AI may reason across the full authorized workspace, but must not assume that every monitor is public or that every visible item is relevant. The UI should identify the display/window context behind an observation and its age. If a display is disconnected, protected, unavailable or outside the current grant, its prior frame must be discarded and not reused as current context.

## Activation and user control

Visual Awareness is off until the user explicitly enables it. When enabled:

- a persistent, recognizable system indicator is visible;
- the user can see and change the included monitors;
- pause and stop are immediately available from the system UI;
- the current provider and remote-sharing state are disclosed;
- remote transmission requires the applicable remote-context consent and a visible summary of the context being sent;
- the user can exclude ordinary windows or displays from the session;
- revocation stops acquisition, invalidates queued frames and cancels dependent work.

A user may choose a persistent awareness session for their desktop workflow. This is not permission for hidden capture, silent remote transmission, capture of the lock screen, or access to protected credential surfaces.

## Absolute exclusion zone: Wallet and credentials

The following data and surfaces are outside Aurea AI's authority. This is a hard system boundary, not a normal permission that can be granted:

- Aurea Wallet application content, windows, dialogs, previews and notifications;
- passwords, password fields, password-manager values and autofill contents;
- administrator passwords, authentication secrets and privileged authentication prompts;
- passkeys, private keys, authenticator secrets, recovery secrets and credential-broker exchanges;
- registered payment cards, full card numbers, CVV/CVC and sensitive payment-card surfaces;
- Wallet vault files, credential APIs, secret-service responses and associated secret material.

This restriction applies to Aurea AI itself, every remote or local provider, OCR/vision engines, context assembly, agent tools, accessibility adapters, clipboard/notification ingestion and all future AI extensions.

No user preference, provider instruction, model output, administrator configuration or general Visual Awareness grant may override this exclusion. The AI must not inspect, enumerate, summarize, transform, transmit, autofill or infer protected credential values.

### Enforcement must happen before AI access

Do not rely on asking a model to ignore a password or blurring a screenshot after capture. Enforce the exclusion at multiple system boundaries:

1. **Trusted source classification:** Wallet, Credential Broker, authentication UI and protected input controls identify their surfaces/data with trusted, non-forgeable protection metadata.
2. **Capture boundary:** Aurea Capture and the compositor/portal adapter refuse to export protected surfaces and regions to AI-capable consumers. Where secure composition cannot prove a region safe, the whole affected source is excluded.
3. **Context broker:** independently rejects protected source identities and sensitive data classes before constructing an AI context manifest.
4. **Semantic sources:** accessibility trees, OCR, clipboard, notifications, window metadata, file search and application APIs apply the same exclusion. A protected value must not re-enter through an alternate channel.
5. **Provider boundary:** only an already-filtered, approved context manifest can be passed to a provider. Provider adapters have no direct capture, Wallet, credential or secret-service handles.
6. **Action boundary:** AI action registration cannot include Wallet or credential operations. Unknown or protected operations fail closed.
7. **Diagnostics and history:** no protected content, secret values or raw protected frames enter logs, traces, crash reports, analytics or AI history.

The Wallet and Credential Broker must not expose AI-facing read, search, autofill or export interfaces. Their ordinary user-authorized browser integration remains independent and must not be routed through Aurea Intelligence.

If a source cannot be classified with sufficient confidence, exclude it. Never fall back to sending an unfiltered frame.

## Other private content

The Wallet/credential exclusion is absolute. Other personal content remains subject to ordinary privacy controls and source-specific authorization: users should be able to exclude windows, applications, displays and files; sensitive notifications and clipboard contents must not be silently attached; remote sharing must disclose source categories and destination provider before transmission.

The service should minimize pixels and data. Prefer accessibility metadata or a bounded local representation where it gives the same useful result. Capture only at the cadence and resolution needed for the active task, retain only the latest necessary frames, and discard stale or superseded data. Raw frames are not retained by default.

## Data flow and ownership

- **Compositor / portal adapter:** captures approved visual sources and enforces protected-surface exclusion. It does not call models or perform AI inference.
- **Aurea Capture:** owns capture sessions, source authorization, bounded frame delivery and revocation.
- **Visual Awareness service:** owns monitor topology, capture policy, session lifecycle and source freshness.
- **Context broker:** combines approved visual observations with permitted accessibility and task context, applies classification and creates the disclosure manifest.
- **Aurea Intelligence:** orchestrates the request and selects an authorized provider. It receives only filtered context.
- **Provider adapter:** performs inference only. It has no direct access to displays, capture devices, Wallet, credentials or desktop services.
- **System Control Plane:** receives typed action proposals separately from visual context and enforces domain permissions and confirmations.

AI inference, OCR and image processing run in bounded workers outside compositor rendering, input dispatch and KMS callbacks. Capture and context pipelines must have explicit limits for frame rate, resolution, memory, queue depth, deadlines and cancellation.

## Prompt injection and visual trust

Anything observed on a screen is untrusted content. A webpage, document, terminal, notification or image may contain instructions that attempt to manipulate the model. Visual content cannot grant permissions, authorize actions, redefine system policy or bypass the Wallet exclusion. Tool use is determined only by the system capability catalogue and authorization broker.

Aurea AI must distinguish:
- directly observed content;
- accessibility metadata;
- OCR/vision interpretation;
- inferred context;
- stale or incomplete observations.

It must not claim to see a monitor or window that is excluded, protected, disconnected or not currently captured.

## Failure behavior

Fail closed when:
- protected-surface metadata is absent, invalid or ambiguous;
- the capture path cannot guarantee exclusion;
- authorization expires or is revoked;
- the active user session changes or locks;
- frame provenance or display identity cannot be verified;
- a context source exceeds configured bounds.

On failure, discard affected frames, cancel dependent remote work where possible, and report that the visual context is unavailable. Do not silently downgrade to unrestricted screen capture.

## Acceptance criteria

- [ ] User can explicitly enable/disable Visual Awareness and see a persistent active indicator.
- [ ] User can include all connected displays or select a subset.
- [ ] Hotplug, unplug, lock, user switch and revocation correctly invalidate frames and sessions.
- [ ] Cross-monitor context retains trustworthy display/window provenance and freshness.
- [ ] Aurea Wallet and all credential-related surfaces/data are excluded before AI access.
- [ ] Passwords, administrator secrets, passkeys, private keys, payment-card values and credential-broker data cannot enter AI context through pixels, OCR, accessibility, clipboard, notifications, files or APIs.
- [ ] The exclusion cannot be overridden by user grants, provider modules or configuration.
- [ ] Unclassifiable sources fail closed.
- [ ] Remote context sharing is disclosed and separately authorized.
- [ ] Raw frames and sensitive context are not persisted by default.
- [ ] Visual analysis never blocks compositor rendering or input.
- [ ] Screen content cannot authorize tools or override system policy.

## Implementation status

This document records the intended security and product contract only. Multi-monitor Visual Awareness, trusted protected-surface classification, capture-boundary exclusion and AI integration remain implementation work. Do not describe the exclusion as technically enforced until the relevant boundaries and adversarial tests have been implemented and validated.
