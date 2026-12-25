# Aurea Text Services

Shared, renderer-independent text capabilities for AureaOS.

The crate is the in-process service core. Public contracts live in `aurea-desktop-api`; the compositor provides focus-safe Wayland delivery; the Shell and native applications consume shared capabilities; Human Interfaces owns presentation. The crate must not depend on legacy compositor backend, a UI toolkit, the Shell, the compositor or AI provider SDKs.

## Architecture

See [Aurea Text and Accessibility Architecture](../../docs/architecture/AUREA-TEXT-AND-ACCESSIBILITY.md) for the approved scope, privacy boundaries, Linux interoperability targets and delivery sequence.

## Module ownership

- `text`: bounded text insertion contracts and target-generation semantics.
- `emoji`: shared catalog queries, variants, selection and recent-use provider.
- `voice` (planned): speech-input session coordination; microphone capture and recognition remain replaceable platform/provider adapters.
- `speech` (planned): read-aloud/TTS orchestration and speech queue contracts.
- `accessibility` (planned): text-specific assistive preferences and coordination; accessible UI semantics and AT-SPI integration remain platform/UI responsibilities.
- `transform` (planned): explicit, permissioned text operations such as correction, translation and rewriting; AI inference remains in Aurea Intelligence.

Planned modules are intentionally not exposed as fake or inert APIs. They will be added when their provider lifecycle, permissions, cancellation, failure semantics and real client integration can be implemented together.
