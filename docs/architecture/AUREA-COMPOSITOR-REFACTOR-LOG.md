# AureaOS compositor decomposition log

## 25 December 2026 — protocol handler boundary

The compositor's protocol trait implementations have been moved out of
`Aurea-Platform/aurea-compositor/src/compositor.rs` into
`Aurea-Platform/aurea-compositor/src/seat_handlers.rs`.

The new module is intentionally narrow: it contains only the transitional
Smithay implementations of `TabletSeatHandler`, `InputMethodHandler` and
`SeatHandler` for `AureaCompositor`. It does not become an input manager and
does not own keyboard, pointer, tablet, session or device policy.

This is a structural extraction, not Smithay removal. The trait adapters still
depend on Smithay and remain an explicit legacy boundary to be replaced after
the compositor's state and coordination responsibilities have been decomposed.

The next compositor refactoring unit remains the large state/constructor
boundary. Keep the root `compositor.rs` as a coordinator, split state by
cohesive ownership, and avoid moving unrelated input, DRM, rendering or
Wayland-server domains ahead of that work.

No tests, builds or CI were run as part of this change.


## 25 December 2026 — keyboard Settings operations

The Settings-facing keyboard operations have been extracted from the root
compositor implementation into `compositor/keyboard_settings.rs` (16 methods).
The module owns the compositor-side coordination for layout selection,
physical keyboard inventory and geometry preferences, and the guided
identification prompt. It does not own hardware event ingestion or key
translation; those remain in the AureaOS input domain.

The root `compositor.rs` now delegates this cohesive Settings boundary to the
child module. The extraction preserves the existing state fields and behavior;
it does not claim that keyboard state ownership has already been moved out of
the compositor. The next refactoring should continue decomposing the remaining
coordinator methods and state by actual ownership boundaries rather than
creating larger catch-all modules.

No tests, builds or CI were run.
