<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Text and Accessibility Architecture

## Status

Approved product and architecture direction. This document defines capability boundaries and implementation targets. It does not claim that speech recognition, text-to-speech, screen reading, Braille, or the complete accessibility stack is already implemented.

## Product promise

AureaOS text capabilities must be coherent across the desktop and every application. The same system-level behavior, permissions, language preferences, accessibility settings and user experience must be available to first-party applications through shared APIs. Third-party applications use established Linux/Wayland interfaces wherever possible and versioned AureaOS APIs only for capabilities that need them.

Accessibility is a platform requirement from the beginning, not a final visual pass. The default experience remains simple; assistive capabilities are discoverable, configurable and available without forcing users into a separate desktop edition.

## Ownership and boundaries

- **aurea-desktop-api** is the canonical, technology-independent contract crate. Its versioned application and accessibility-related types are evolving internal foundations; they are not yet a released stable public SDK. Capability identifiers, typed requests/results and preference contracts belong here as they are implemented. Visual theme preferences remain in `appearance`.
- **aurea-text-services** owns shared text-domain orchestration and providers: text insertion requests, composition helpers, emoji/symbol lookup, voice-session coordination, read-aloud coordination, text transformations and shared text preferences. It does not own UI, microphone hardware, Wayland seat objects, AI provider SDKs or media decoding.
- **aurea-compositor** owns authoritative keyboard focus, active text-input identity, focus-generation validation and Wayland text-input delivery. It never performs speech recognition or model inference.
- **aurea-shell** presents the shared picker, dictation state and user controls. It is not the final insertion authority and does not own duplicate catalog/history stores.
- **aurea-human-interfaces** owns Fluent symbols, shared accessible controls, labels, focus visuals, scaling, motion and presentation tokens.
- **aurea-media** remains the single owner of audio/video decoding and playback primitives. Microphone capture and audio routing must integrate with the system audio stack rather than introducing a private audio server.
- **Aurea Intelligence** owns AI provider selection, orchestration, context disclosure and model requests. It consumes explicit microphone/text capabilities; it does not own the microphone or bypass system permissions.
- **Accessibility infrastructure** exposes application semantics and assistive-service integration. It is not replaced by a private screen-reader protocol inside Text Services.

The in-process service core is the first deployment shape. Do not introduce an always-on monolithic daemon merely to group these features. Add process boundaries only when security, lifecycle, hardware access or independent availability demonstrably require them.

## Public accessibility API

The public Rust entry point is `aurea_desktop_api::accessibility`. It provides `AccessibilitySnapshot`, `AccessibilityProvider` and the system-owned `AccessibilityController`, plus typed preferences for assistive mode, text/UI scale, contrast, motion, transparency, focus/caret emphasis, pointer size, keyboard assistance, spoken feedback, captions, mono audio, audio descriptions and visual/haptic alerts. Applications consume a read-only provider and subscribe to complete snapshots; only the system service publishes changes. This in-process controller is the first-party contract implementation, not yet a cross-process IPC service. Future SDK/IPC transport must preserve the same snapshot and permission semantics.

The existing `appearance` API continues to own theme and semantic visual appearance. Its overlapping visual accessibility values must be synchronized from the canonical accessibility provider by the system settings/runtime layer; applications must not maintain competing independent copies.

## Shared text capability families

### 1. Text input and composition

- Focus-aware insertion into the exact active text-input object, not merely the currently focused window.
- Composition and pre-edit lifecycle, input-method status and cancellation.
- Unicode, grapheme-aware editing, international keyboard layouts, dead keys and input-method interoperability.
- Explicit outcomes for inactive, stale, denied, unavailable and failed targets.
- No synthetic global keystrokes, hidden clipboard writes or capture of unrelated typed text as fallback.
- Text insertion is a capability with a caller identity and permission scope, not unrestricted injection.

### 2. Emoji and symbols

- One canonical Unicode/CLDR catalog, localized search metadata, categories, variants and shared recent-use state.
- The native Emoji Picker is one client of the service, not the owner of its data or behavior.
- Emoji selection may be returned as a value to an authorized app or inserted through the focus-safe provider.
- Stickers and animated emoji are separate content types with provenance, licensing and bounded resource policies. Reuse aurea-media decoding; do not create another decoder.

### 3. Voice input and dictation

- A microphone control uses the existing Fluent semantic symbol `SymbolName::AudioInputMicrophone` (Regular/Filled variants, source asset `Mic`). Do not create a second visually inconsistent microphone glyph.
- The microphone control is a future entry point for **Dictation**. It is visibly unavailable when no authorized speech-input provider exists; it must never pretend to be active.
- Dictation is an explicit start/stop session. Show clear idle, requesting-permission, listening, processing, inserting, completed, unavailable and error states.
- Show a persistent, unmistakable listening indicator while capture is active. Provide immediate stop/cancel and a visible microphone privacy status.
- Request microphone permission at the point of use, identify the capture device and explain whether recognition is local or remote before audio leaves the device.
- Speech recognition produces a bounded transcript preview. The user can correct, accept or cancel it. Insertion uses the same focus-generation and target-validation path as emoji/text insertion.
- Language, locale, punctuation, formatting, push-to-talk and optional continuous dictation preferences are explicit and user-controlled. No ambient listening, hidden recording or raw audio retention by default.
- Speech provider lifecycle, model availability, network requirements, latency and failure are surfaced honestly.
- AI assistance is a separate action from dictation. The microphone icon must not silently submit speech to an AI conversation or upload unrelated context.

### 4. Text-to-speech and reading assistance

- Read selected text, the focused control, notifications or explicitly authorized content aloud.
- Screen-reader speech and user-invoked read-aloud share compatible speech output backends but remain distinct interaction modes.
- Support voice, language, rate, pitch/volume where the backend permits, pause/resume, stop and speech queue interruption.
- Respect selection boundaries and document/application permissions. Never read arbitrary background windows merely because they exist.
- Evaluate Speech Dispatcher as a backend abstraction and preserve compatibility with established Linux speech synthesizers.

### 5. Text accessibility and assistive interaction

- Accessible names, roles, descriptions, values, states, actions and change notifications for every native control.
- Logical reading order, landmarks, headings, lists, tables, links, editable text semantics, selection ranges and caret position.
- Keyboard-only operation, visible focus, predictable tab order, no keyboard traps and configurable shortcuts.
- Screen-reader navigation, announcements, focus tracking and verbosity controls.
- Refreshable Braille display integration and text routing where supported by the Linux accessibility stack.
- Screen magnification, text/UI scaling, high contrast, color-independent status, reduced motion/transparency and focus/caret enhancement.
- User-adjustable font family, size, weight, line height, paragraph spacing, letter/word spacing and text width. Optional readability-oriented fonts must never be forced or used as a substitute for semantic accessibility.
- On-screen keyboard, switch/alternative input and dwell interaction where supported.
- Captions, subtitles, transcripts and clear audio-device feedback for multimedia.
- Error announcements, confirmation summaries, undo/recovery and accessible progress feedback.
- Localization and correct bidirectional text, including mixed-direction editing.

## Linux interoperability strategy

- Preserve native Wayland text-input and input-method protocols for application editing. AureaOS services must not replace normal typing.
- Evaluate and integrate **AT-SPI2 over D-Bus** as the application/assistive-technology interoperability layer. Do not invent a private incompatible accessibility tree.
- Evaluate **AccessKit** as a Rust-facing abstraction for AureaOS-native accessible UI controls, while keeping AT-SPI2 as the interoperability target. Confirm actual Wayland/toolkit support before selecting the adapter.
- Validate native controls with real assistive technology such as Orca; investigate Braille support through the established Linux stack, including BRLTTY where appropriate.
- Evaluate Speech Dispatcher for text-to-speech backend switching. Speech recognition remains a separate provider capability; do not assume Speech Dispatcher supplies speech-to-text.
- Integrate microphone capture and audio routing with PipeWire and the existing Fedora audio stack. Permission and capture indicators remain AureaOS responsibilities.
- For third-party applications, use their toolkit's supported AT-SPI and Wayland semantics. AureaOS-specific IPC/SDK access is an additive, versioned capability and never a prerequisite for ordinary accessible application behavior.

## AI boundary and privacy

Aurea Intelligence already defines `ai.dictation`, `ai.read-aloud` and `ai.accessibility`. Keep those capabilities aligned with this architecture:

- `ai.dictation` may consume microphone audio only after an explicit user action and a microphone permission grant.
- `ai.read-aloud` may receive selected or otherwise explicitly authorized text only.
- `ai.accessibility` may assist with reading or describing content only after the user invokes the action and the required content capability is granted.
- AI provider modules receive typed, scoped data, not ambient microphone, screen, clipboard or keyboard access.
- Local speech recognition should be preferred when quality, language coverage and hardware make it practical; remote processing must disclose destination and transmitted data.
- Raw audio and transcripts are not retained by default. Any history or training use requires a separate, explicit policy and consent.
- Dictation must remain useful without AI connectivity when a local speech provider is available. AI must never be a boot/login/input dependency.

## Delivery sequence

1. Finish focus-safe text insertion and migrate all Picker selection to the shared provider.
2. Complete the canonical emoji catalog, symbols, licensing and shared recents.
3. Establish accessible semantic contracts and AT-SPI2/AccessKit feasibility for native AureaOS controls; verify with Orca.
4. Implement text preferences and shared rendering/accessibility behavior: scaling, spacing, focus/caret, contrast, reduced motion and keyboard operation.
5. Integrate read-aloud/TTS through a replaceable speech backend.
6. Integrate microphone permission, capture status and a replaceable speech-to-text provider; then activate the Fluent microphone control for dictation.
7. Integrate AI dictation, read-aloud and accessibility actions through Aurea Intelligence, with separate scopes and explicit consent.
8. Add Braille, alternative input, captions and further assistive integrations through established Linux interfaces.
9. Expose the same capabilities to third-party developers through documented, versioned and permissioned APIs after the in-process contracts are stable.

## Completion criteria

A capability is not complete because an icon, enum or settings switch exists. It is complete only when provider lifecycle, permissions, accessible UI, native-app integration, third-party boundary where applicable, failure/cancellation behavior, localization, persistence policy and real assistive/hardware validation are implemented. Unsupported states must be truthful and safe.
