<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Quaero — Unified Search and Aurea Intelligence

## Status

Approved product direction and architecture contract. Quaero's global search UI is an early presentation foundation only. This document does not claim that local indexing, web search, calculator, currency conversion, chatbot or AI orchestration is implemented.

## Product principle

Quaero is the visible identity and interaction surface of AureaOS global search: the user-facing mask of Aurea Intelligence. Quaero is not a competing search engine or an isolated assistant. Aurea Intelligence is the intelligence and orchestration layer behind it: it interprets requests, plans and coordinates searches, invokes the appropriate local search services and online adapters, and uses the configured AI provider to read, explain, summarize and combine authorized results. Quaero exposes that coordinated work in one consistent experience.

Quaero can run as a standalone desktop-facing service while Aurea Intelligence integration is being completed. Its contracts must be designed for the final connection from the beginning: standalone operation is a delivery milestone, not a separate architecture or a second search brain. When Aurea Intelligence is unavailable, Quaero may expose explicitly available basic local results through the same contracts; it must never pretend that AI interpretation or document analysis occurred.

The user should not need to choose which backend to use. A query entered in Quaero is submitted to Aurea Intelligence, which coordinates the relevant local indexes, deterministic tools and online providers, then returns typed results and optional AI-generated explanations. Quaero presents them with clear provenance, capability state and consent boundaries.

## Two operating states

### Offline — local-first search

When AureaOS has no usable Internet connection, Quaero remains fully useful for local tasks:

- installed applications and launch actions;
- files and folders from approved local indexes and locations;
- system settings and supported desktop actions;
- local dictionary and spelling services;
- local calculator and unit conversions;
- recent items and other locally available system information.

Offline results must not wait for remote providers or display fake web results. Remote search, live exchange rates and remote ChatGPT requests are marked unavailable or omitted with a clear explanation. If a local AI provider is installed and configured in the future, it may offer offline conversation as a separately identified capability; the system must never imply that a remote provider is available offline.

### Online — local search plus the wider world

When Internet connectivity is available, Quaero keeps all local results and adds online intents:

- web and news search through configured search adapters;
- conversational questions through Aurea Intelligence and the selected AI provider;
- live currency and exchange-rate conversion through a current-data source;
- calculator, unit conversion and date/time utilities;
- supported service and knowledge lookups;
- AI-assisted explanations, summaries, translation and follow-up conversation.

Network availability is a capability signal, not a guarantee that every provider is healthy. Each adapter reports its own authentication, quota, timeout and service status. If the network drops during a request, Quaero preserves local functionality and explains which online operation failed.

## Query routing

Aurea Intelligence owns request interpretation and orchestration. It uses deterministic intent classification and policy checks before invoking a model, and delegates retrieval to narrowly scoped search services. The router can classify a query into one or more bounded intents:

- `LocalApplicationSearch`
- `LocalFileSearch`
- `LocalSettingsSearch`
- `SystemAction`
- `Calculator`
- `UnitConversion`
- `DictionaryLookup`
- `WebSearch`
- `CurrencyConversion`
- `DateTimeUtility`
- `AiConversation`
- `AiAssistedTask`

Simple, deterministic tasks must not be sent to a language model unnecessarily. For example, arithmetic is evaluated by the calculator service; currency conversion uses a timestamped rate source; opening a local application uses the application registry. Aurea Intelligence is used for natural-language conversation and tasks that benefit from model reasoning.

Ambiguous natural-language queries may offer combined results: local matches first, then web/AI results when online. The user can continue a result as a conversation without leaving Quaero.

## Unified interaction model

- One global entry point and keyboard shortcut.
- One query field; intent is inferred without forcing the user to select a mode first.
- Results grouped by useful categories (Applications, Files, Settings, Tools, Web, AI) with local results prioritized.
- A conversational result can expand into a persistent chat thread in Quaero.
- The user can start a blank conversation directly from the same surface.
- Follow-up prompts retain only the context the user has authorized.
- Search results, tools and AI answers show their source or provider where relevant.
- Users can stop/cancel remote work, switch provider where available, and retry failed operations.
- Keyboard navigation, accessibility, localization and light/dark appearance use Aurea Human Interfaces.

## Aurea Intelligence integration

Quaero is the primary first-party client and presentation mask of the shared Aurea Intelligence service. It must not embed ChatGPT SDKs, provider credentials, provider-specific protocol code or a duplicate AI/search orchestrator.

- Provider connection is configured once per user in Aurea Settings.
- Quaero, the desktop chatbot and authorized applications reuse the same provider profile and default selection.
- A conversation request includes only the prompt and context sources the user has selected or explicitly approved.
- Web results or local files are not silently attached to a conversation. The user sees the source set before it is sent to a remote provider.
- Provider output is untrusted content. It can suggest an action, but system actions are executed only through typed AureaOS APIs with permission checks and confirmation where consequential.
- If no remote provider is configured, Quaero still provides local search and deterministic tools.

## Tool adapters

Tools are independent of AI providers and can be used by both direct query routing and AI-assisted flows:

- Calculator: deterministic local arithmetic and expression evaluation.
- Unit conversion: deterministic conversions with explicit units.
- Currency conversion: requires a current, timestamped exchange-rate source; show rate timestamp and source, and clearly label estimates.
- Web search: a replaceable search adapter returning structured results, canonical URLs, snippets, publication metadata when available and source attribution.
- Local search: application registry, settings registry, file index and dictionary service, each with its own scope and permissions.

AI may explain or combine tool results, but must not fabricate a live rate, search result, source or tool execution. If a tool is unavailable, return a typed unavailable result rather than guessing.

## Connectivity and privacy

- Use the system network service's connectivity state and adapter health; do not infer Internet availability from a single failed search request.
- Local search never requires network access.
- Online requests disclose the destination provider and the context being transmitted.
- Do not upload file contents, clipboard, screen captures, browser history or local search indexes merely because a query is typed.
- A user may explicitly choose local results as context for an AI conversation.
- No ambient capture or background upload is permitted.
- Provider credentials remain in the protected per-user credential service.
- AI, web and utility operations run outside compositor render and input paths, with bounded workers, cancellation, deadlines and backpressure.

## Architecture boundaries

- Quaero: query field, intent routing, result ranking/presentation, conversation surface and source disclosure.
- Aurea Intelligence: provider profiles, AI request orchestration, context policy, permissions, streaming and cancellation.
- Local search services: application, file, folder, settings and dictionary indexes.
- Tool services: calculator, conversion, date/time and other deterministic operations.
- Online adapters: web search, exchange rates and future external knowledge sources.
- Aurea Desktop API: stable provider-neutral request, response, event and tool contracts.
- Aurea Network/Settings integration: connectivity state and user-facing network status.

No model SDK or remote network call belongs in Quaero's UI thread or compositor.

## Delivery sequence

1. Define provider-neutral Quaero request, result, provenance and streaming contracts in `aurea-desktop-api`, with Aurea Intelligence as the orchestrator.
2. Implement the standalone Quaero service boundary and local application/settings search adapters; integrate file search when its index/portal contract is ready.
3. Connect Quaero requests to Aurea Intelligence and shared per-user provider profiles; keep the standalone fallback on the same contracts.
4. Add Aurea Intelligence orchestration for local retrieval, deterministic calculator/unit conversion and connectivity-aware online/offline planning.
5. Add web-search adapter with source attribution, invoked through Aurea Intelligence.
6. Add permissioned file-content extraction and AI reading/summarization: search returns matches first; the user selects/authorizes the file or excerpt before content is passed to the AI provider.
7. Add one-shot chat and follow-up conversation in the same Quaero surface.
8. Add currency conversion with timestamped exchange-rate source and clear freshness.
9. Add further online tools behind independent adapters and permission policies.
10. Validate keyboard-first UX, offline behavior, network loss, provider errors, privacy disclosure and physical desktop performance.

## Acceptance criteria

- [ ] Quaero remains useful with the network disconnected.
- [ ] Local app/file/settings results do not depend on AI or Internet.
- [ ] Simple arithmetic and unit conversion use deterministic local tools.
- [ ] Online results appear only when their specific adapter is available.
- [ ] Currency rates always include source and timestamp.
- [ ] Web results preserve canonical source URLs and provenance.
- [ ] Quaero is a presentation/client layer; Aurea Intelligence owns query understanding, search orchestration and AI interpretation.
- [ ] No provider credentials or SDKs live in Quaero.
- [ ] File search returns scoped matches first; file contents are extracted and sent to AI only after explicit user authorization.
- [ ] The provider configured once per user is shared with the desktop chatbot and other authorized clients.
- [ ] No local content is attached to remote requests without explicit user selection and disclosure.
- [ ] Network loss, missing credentials and provider failure never block local search.
- [ ] All asynchronous operations support cancellation and bounded resource use.
- [ ] Search and AI operations never block compositor rendering or input.

## File search and AI reading flow

A file query is handled as a coordinated workflow, not as an unrestricted filesystem read:

1. Quaero submits the query to Aurea Intelligence.
2. Aurea Intelligence invokes the authorized local file-search service with the user's permitted search scope.
3. The file service returns matching metadata and bounded snippets, not arbitrary file contents.
4. Quaero presents the matches and lets the user choose a file or excerpt.
5. Only after the user authorizes reading, Aurea Intelligence requests bounded extraction through the document capability, applies the relevant permission and privacy checks, and sends the selected content to the configured AI provider when remote processing is required.
6. Aurea Intelligence streams a summary, explanation or answer back to Quaero, preserving links to the original files and source provenance.

Searching for a file does not itself grant permission to read or upload it. Local-only extraction and local AI, if available, must be identified distinctly from remote provider processing.

## Explicit non-goals

- No cloud-only global search.
- No requirement for ChatGPT or any AI provider to launch applications or find local files.
- No silent indexing or upload of the user's home directory.
- No fabricated live data when offline or when a source fails.
- No unrestricted model execution of shell commands or privileged system actions.
