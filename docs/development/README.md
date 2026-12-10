<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Development Workflow

This directory contains focused engineering procedures and technical references. It is not a historical log.

## Documents

- [Documentation maintenance and source-of-truth policy](DOCUMENTATION-MAINTENANCE.md) — status vocabulary, ownership, historical notes, bilingual rules and review checklist.
- [Project maintenance and audit handbook](../architecture/PROJECT-MAINTENANCE-AND-AUDIT.md) — operational inventory, architecture links, current risks, and grouped maintenance procedures.

## Source-of-truth rules

- `main` remains the integration/release baseline. Focused feature branches are permitted for isolated work; merge only after the owner explicitly requests or approves it. Document the active branch in the relevant work record when it materially affects status.
- Keep durable implementation status in the relevant source, architecture, and product documents. A chronological diary may preserve dated hardware observations and historical checkpoints, but it must not override current architecture or product specifications.
- Record validation only when its output was actually observed, and distinguish automated CI from ISO and physical-hardware validation.
