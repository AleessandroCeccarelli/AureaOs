<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Shared Resource Archives

This directory holds reviewed source resources that are shared by system components but are not part of the Human Interfaces visual design collection.

## Current archive

- **`color-profiles/`** — curated ICC source archive, grouped into monitor-specific display profiles, first-party AureaOS profiles and generic reference/working-space profiles.

## Admission and ownership

- Preserve original profile bytes and retain provenance, checksums, licensing and review metadata.
- Never treat a generic working-space profile as a monitor calibration profile.
- The archive is not the runtime profile store. The `aurea-color` service owns runtime profile storage and profile-management behavior.
- Do not commit generated runtime state, machine-specific diagnostic output or unreviewed binary placeholders here.

Each resource collection owns its detailed format and admission rules in its local README.
