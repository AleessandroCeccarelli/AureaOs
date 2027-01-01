<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Shared APIs

This directory contains shared, reusable Rust contracts and service cores consumed by AureaOS desktop components. It is not a home for compositor internals, application-specific UI, or duplicated Linux platform infrastructure.

## Crates

- **`aurea-app-window`** and **`aurea-app-window-wayland`** — the one window model every application is written against, and its native Wayland back end ([App Window](../docs/architecture/AUREA-APP-WINDOW.md)).
- **`aurea-ui-paint`** — software painting shared by every application: anti-aliased rounded shapes, clipping and shaped text ([UI Paint](../docs/architecture/AUREA-UI-PAINT.md)).
- **`aurea-desktop-api`** — technology-independent contracts shared between desktop components and first-party applications. It contains no privileged Aurea Intelligence host identity or broker authentication implementation.
- **`aurea-capture`** — capture-session contracts and coordination core.
- **`aurea-color`** — ICC profile inspection and color-management services.
- **`aurea-font-services`** — renderer-independent font catalog and fallback services.
- **`aurea-font-client`** — shared application-side `FontCatalog1` D-Bus client; applications consume generation-consistent metadata and immutable face bytes through `FontCatalogProvider` without implementing transport.
- **`aurea-notifications`** — system notification service core: identity, policy, history, expiry and presentation hand-off behind the shared `NotificationProvider` contract.
- **`aurea-power-manager`** — modular, policy-driven power-management service core.
- **`aurea-text-services`** — shared text, emoji and input-content services.

## Boundary rules

- Keep public contracts independent of compositor implementations, DRM/KMS providers, EGL and renderer-specific types.
- Put platform integration behind adapters owned by the relevant platform component.
- Keep UI presentation in Shell or Human Interfaces; APIs expose state, capabilities and operations, not duplicated widgets.
- Give each crate one clear domain responsibility. Add a new crate only when it creates a real ownership or dependency boundary.
- Keep service authorization and validation in the owning service; UI visibility is never an authorization boundary.

The root Cargo workspace remains the single source of truth for membership and dependency resolution.
