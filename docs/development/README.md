<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Development Workflow

This directory contains focused engineering procedures and technical references. It is not a historical log.

## Documents

- [Project maintenance and audit handbook](../architecture/PROJECT-MAINTENANCE-AND-AUDIT.md) — operational inventory, architecture links, current risks, and grouped maintenance procedures.

## Source-of-truth rules

- The `main` branch is the only development branch. Do not create, use, or merge work branches.
- Keep current implementation status in the relevant source, architecture, and product documents; do not maintain a separate chronological development log.
- Record validation only when its output was actually observed, and distinguish automated CI from ISO and physical-hardware validation.
