<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Documentation

This directory contains technical, operational and product documentation. Repository ownership and crate membership are documented by the README files beside their implementation directories; the root README and root-level product documents remain the project entry points.

## Documentation areas

- **`architecture/`** — component boundaries, system architecture, platform integration, APIs, rendering and technical design decisions. Start with [`architecture/README.md`](architecture/README.md), which defines document authority, scope and intentional language pairs.
- **`development/`** — contributor workflows, build procedures and development environment guidance.
- **`testing/`** — test strategy, coverage maps and verification procedures. Test execution status must always be tied to a specific source revision.
- **`security/`** — security boundaries, threat considerations and security procedures.
- **`product/`** — product specifications and release scope. Start with [`product/README.md`](product/README.md) for document authority and canonical ownership.
- **`apps/`** — application-specific technical and user-facing documentation. Start with [`apps/README.md`](apps/README.md) for per-application documentation and ownership.
- **`human-interfaces/`** — native UI contracts, appearance integration and implementation-facing Human Interfaces documentation. Start with [`human-interfaces/README.md`](human-interfaces/README.md) for ownership boundaries and implementation status. Canonical visual specifications, assets and design tokens live in [`Aurea-Design/README.md`](../Aurea-Design/README.md); native Rust primitives live in `components/aurea-human-interfaces/`.
- **`media/`** — media pipeline and supported-format documentation.
- **`design/`** — cross-cutting design/architecture specifications that do not belong to one application.

## Italian documentation

- **`it/`** — Italian-language technical and operational documentation. Keep the Italian and English editions aligned when both exist.

## Documentation rules

1. Put a document in the area that owns its subject; do not create another copy to make it easier to find.
2. Keep implementation status, intended behavior and historical decisions clearly distinguished.
3. Link to the canonical source of truth instead of duplicating a specification or configuration.
4. Update affected links when a document is moved or renamed.
5. Record the exact source revision for claims about builds, CI, tests or hardware validation.
6. Keep user-facing product decisions in product specifications and implementation contracts in architecture documentation.
7. Do not treat a roadmap item or design document as evidence that the feature is implemented.

The root-level `VISION.md`, `ROADMAP.md`, `PHILOSOPHY.md`, `TECHNOLOGY.md` and `PRODUCT_EXPERIENCE.md` remain intentional project entry points.
