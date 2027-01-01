<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Appearance and Aurea Lumen — Exploratory Architecture

## Project maturity and intent

AureaOS is an actively developed operating-system project. A desktop session was observed running on the target Lenovo hardware on 7–8 December 2026; this milestone does not mean that every desktop service, appearance control or Lumen capability is complete. This document records exploratory product direction and API experiments; it is not a final visual standard, a release promise, or a guarantee that every described capability will ship.

Names, modes, architecture, APIs, palette values, geometry, interaction patterns and implementation choices may change during development. They should be revised when testing, accessibility review, hardware validation, developer feedback or better technical options justify it.

The terms **proposed**, **experimental**, **implemented contract**, and **runtime implemented** must be used accurately. A type or document does not prove that a complete service exists.

## Current direction

The current naming proposal is:

- **Aurea Appearance** — system appearance and accessibility preferences.
- **Aurea Lumen** — environmental display color adaptation, distinct from Light/Dark theme selection.
- **Aurea Form** — the current proposed name for geometry and surface language.
- **AureaOS Human Interfaces** — the evolving design-system project.

These names are working product terminology and may be renamed or reshaped.

## Aurea Appearance — proposed contract

The current API direction covers Automatic/System, Light and Dark theme preferences, a resolved color scheme, semantic palette identity, form profile and accessibility preferences.

The current `PaletteId::Aurea` and `FormProfile::Aurea` are provisional identifiers, not a promise of the retired blue-gray/warm-accent palette. The approved visual direction is Windows 11 color continuity: neutral light/dark surfaces, graphite text and a blue interactive accent. Applications should consume semantic roles and shared tokens rather than assume that present-day hex values or corner radii are permanent.

The current token file is a working source of truth for the present design iteration. It may evolve or be reorganized as Human Interfaces matures.

## Aurea Lumen — proposed feature

Aurea Lumen is the current name for system-level warm display adaptation. Its proposed modes are:

- **Manual** — explicit user control.
- **Schedule** — a local-clock interval.
- **Solar** — sunrise/sunset using a permission-aware location/time source.
- **Ambient** — a supported ambient-light sensor.
- **Automatic** — select an available trusted source according to policy.

This list and its fallback order are proposals subject to feasibility, privacy, usability and hardware validation. Sensor absence, stale readings or errors must not be silently interpreted as darkness. Local scheduling should remain possible without location access. Ambient hysteresis is a candidate technique to avoid rapid switching.

Lumen is intended to remain conceptually separate from the Light/Dark theme, although the final UX and implementation may evolve.

## API and implementation boundaries — current proposal

- Desktop API defines portable contracts and preferences.
- Shell/settings owns user interaction and, when implemented, preference persistence.
- Sensor and time providers supply measurements and time/solar data.
- A policy coordinator determines effective behavior.
- Compositor owns physical output color adjustment.
- Compatible applications may observe system appearance; they should not independently apply a duplicate system display filter.

These are proposed ownership boundaries, not a statement that all services or IPC are implemented.

## Guidance for application developers

While these contracts and services are still evolving, developers should:

1. Prefer the shared appearance contracts and semantic tokens over hard-coded assumptions.
2. Expect names, token values and API details to evolve before a stable compatibility commitment.
3. Avoid depending on provisional numeric colors or geometry values.
4. Follow accessibility and readable-contrast requirements.
5. Treat undocumented behavior as unstable and check the repository for updates.

A future stability policy and API versioning/deprecation process must be defined before promising long-term compatibility.

## Current implementation status

Rust contracts currently exist for appearance identity and Lumen preferences. The existing Shell Night Light model and OpenGL ES output adjustment path are foundations, not a complete Lumen service. The Lenovo desktop milestone does not establish that the Appearance provider, settings UI or environmental adaptation is available.

Concrete appearance provider, sensor discovery, solar/time provider, policy coordinator, persistence, native settings controls and application-facing IPC remain implementation work. Physical hardware validation is also outstanding.

## Review and evolution

Revisit this document as implementation and testing provide evidence. Do not preserve a decision merely because it has been documented. Record significant changes and their rationale in the development log, update the API and Human Interfaces specifications together, and distinguish breaking experimental changes from stable contracts.


## Implemented Shell module boundaries — 2027-01-01

The Shell implementation now separates the appearance preference domains:

- `appearance/manager.rs` is the session-level coordinator. It delegates theme and typography operations and does not own their persistence or resolution rules.
- `appearance/theme/` owns theme preference loading, persistence and mapping to the effective color scheme.
- `appearance/typography/` owns font-family preference validation, persistence orchestration and resolution against the AureaOS font catalog.
- `appearance/persistence/atomic_writer.rs` provides the shared private atomic configuration writer used by both preference stores.
- `runtime/appearance_bus/access.rs` owns D-Bus caller authentication, capability enforcement and update throttling.
- `runtime/appearance_bus/interface.rs` owns the Appearance1 wire adapter and delegates access decisions to the access component.
- `runtime/font_catalog_bus/session.rs` owns registration and lifetime of the shared Desktop1 bus connection.
- `runtime/font_catalog_bus/signals.rs` owns coalescing provider notifications and emitting Desktop1 change signals.

These boundaries describe the current Shell source layout. They do not imply that all appearance concerns have become system-wide daemons or that every client receives a live provider automatically. Theme and typography remain separate persisted preferences; the font service remains the authority for catalog resolution.

The Shell connects the accessibility provider before starting Desktop1. Persisted theme initialization occurs at that connection boundary, before Desktop1 subscriptions are established. The D-Bus session transport must not independently reinitialize appearance state.


The shared Desktop API now mirrors these responsibilities in separate modules: `semantic.rs` contains stable theme, palette, form and motion identities; `snapshot.rs` contains the resolved immutable appearance state and its accessibility projection; `controller.rs` contains the in-process publisher/subscriber contract; and `wire.rs` retains protocol identifier conversion. The public `appearance` module re-exports the existing contract types so consumers do not need to depend on internal module layout.
