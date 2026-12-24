<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Shell

This directory contains the native desktop Shell crate, `aurea-shell`.

## Responsibility

The Shell coordinates the user-facing desktop session: session lifecycle, shell surfaces and interaction flows, event coordination, and presentation of shared desktop capabilities through the documented AureaOS APIs.

## Boundary rules

- Keep session and shell interaction policy here.
- Use `Aurea-APIs/` for shared contracts and service interfaces.
- Use `components/aurea-human-interfaces` for native shared UI primitives and `Aurea-Design/` for their canonical visual resources.
- Treat compositor-owned window, output and input state as authoritative; do not create competing copies of compositor policy.
- Do not implement DRM/KMS, EGL, GBM, libinput or device/session managers in Shell. Those belong to the platform integration layer and the maintained Linux platform infrastructure.

Keep the Shell independent from the compositor's internal implementation wherever a shared contract is sufficient.

## Shell runtime module boundaries

The `runtime` module is a composition root around one session-scoped `ShellRuntime`. Its state and constructors remain in `src/runtime.rs`; behavior is split by domain in `src/runtime/`:

| Module | Owns |
|---|---|
| `clipboard.rs` | Trusted Shell access to the shared Clipboard provider and per-application grants. |
| `text.rs` | Input-method attachment, text insertion, Emoji recents and asynchronous insertion replies. |
| `presentation.rs` | Dock, theme, motion, Night Light, pointer and workspace tiling presentation policy. |
| `lifecycle.rs` | Session activation/shutdown and the Shell event loop. |
| `power.rs` | Power request confirmation, asynchronous platform replies and presentation state. |
| `interaction.rs` | Semantic interactions received from the compositor and Shell-owned state transitions. |
| `preferences.rs` | Locale and desktop preference accessors, plus Trash presentation state. |

These are modules within one Shell runtime, not separate daemons or independently scheduled services. Cross-domain coordination stays explicit through `ShellRuntime`; shared contracts remain in `Aurea-APIs/aurea-desktop-api`. A private helper is exposed with `pub(super)` only when another runtime submodule or the runtime's own internal verification needs it. The split must not change runtime behavior or public API signatures.
