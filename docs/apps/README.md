<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Application documentation

This directory contains application-specific documentation. Each application owns one subdirectory named after its stable product identifier; keep Italian and English editions together when both are maintained.

## Documented applications

| Application | Documentation | Scope and current boundary |
|---|---|---|
| **Aurea Terminal** | [English](aurea-terminal/README.en.md) · [Italiano](aurea-terminal/README.it.md) | Native Wayland application (themed chrome, tabs, menus, command palette, find, preferences panel, HiDPI, links, prompt navigation) over the backend/runtime crates, with explicit gaps: menu publication to the Shell, localization, persistent preferences, and appearance/notification provider wiring. Unit-tested; not yet verified on AureaOS. |
| **Conspectus** | [English](aurea-conspectus/README.en.md) · [Italiano](aurea-conspectus/README.it.md) | Viewer for PDF, images and plain text, with printing (the Preview role). Foundation only: presentation-independent core (type detection, image/text documents, view state, print settings) with unit tests; no window, PDF reader or printing yet. |

## Ownership and authority

- The [Application and Component Catalog](../product/APPLICATION-CATALOG.md) owns the authoritative product inventory, names, release scope and product-level status.
- The [Product documentation index](../product/README.md) defines product-specification ownership and compatibility-policy authority.
- Application documents describe application-specific behavior and current implementation boundaries. They must not redefine product release scope or claim completion beyond source evidence.
- Crate READMEs beside implementation code own crate membership, module responsibility and local engineering rules. They complement, but do not replace, the user-facing application documentation.
- Technical architecture documents own cross-component boundaries and implementation decisions. Link to them rather than duplicating their full specifications here.
- Maintain bilingual documents together. When one edition changes, apply the equivalent correction to the other in the same commit.

## Adding an application

1. Confirm its product name and status in the Application and Component Catalog.
2. Create `<application-id>/` and add the required language editions.
3. State what exists, what is planned, and what is not implemented.
4. Link to the owning product and architecture documents.
5. Update this index in the same commit.
