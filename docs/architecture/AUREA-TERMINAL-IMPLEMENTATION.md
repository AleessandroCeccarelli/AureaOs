<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
# Aurea Terminal — implementation architecture

## Completion and AI extension contract

Completion is a first-class, local-first capability. Inline ghost text and explicit Tab completion are separate presentation modes. Providers return structured candidates and never mutate the command line. Provider work must run on bounded background workers, never on the graphical event loop.

Local command, filesystem, shell-native and history providers must work offline. AI is disabled by default and eligible only when the user explicitly enables it and selects the AiOptIn privacy mode. Codex is a supported future integration target, not a hard dependency; local models, hosted services and future agents use the same provider contract.

AI providers receive only the minimum current-line context needed for a request. PTY output, environment variables, secrets, full history and file contents are never sent by default. AI output is untrusted suggestion data: it is displayed for review and never executed automatically. The terminal remains fully useful with AI absent or unavailable.

## Delivery sequence

1. Establish PTY/session, VT adapter and independent screen-model crates.
2. Complete VT semantics, lifecycle, input/output and clipboard behavior.
3. Add the provider contract, candidate ranking/deduplication, settings and privacy gate.
4. Add local command/path and history providers, then shell-native completion adapters.
5. Add inline ghost text and accessible Tab completion UI.
6. Add an opt-in Codex adapter, then other AI providers through the same extension boundary.
7. Integrate and validate on the AureaOS Live ISO.
