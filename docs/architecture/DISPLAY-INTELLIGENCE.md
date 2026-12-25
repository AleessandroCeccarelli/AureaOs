<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Display Intelligence

**Status:** target architecture and product requirements. The former compositor display path was removed; the current compositor crate does not provide active display presentation.

## Ownership

- Aurea DRM owns device identity and inventory contracts.
- Aurea KMS owns atomic modesetting, presentation completion, buffer retirement, rollback and recovery.
- Aurea Session owns access to display devices and pause/resume lifecycle.
- Display Intelligence owns hardware-neutral capability interpretation and product mode-selection policy.
- The compositor coordinates window/scene behavior and consumes display service contracts.
- Settings presents user-facing display configuration through the unified System Settings surface.

These are target ownership boundaries. The source inventory must verify the exact APIs and identify missing links.

## Product requirements

- Stable display/output identity.
- Connector and mode discovery.
- Resolution, refresh-rate and scale selection.
- Multi-monitor placement, orientation and transform.
- Hotplug and unplug handling.
- Safe enable/disable, modeset rollback and session pause/resume.
- HiDPI and fractional-scale behavior where supported by the complete client/rendering path.
- Clear separation between advertised capability and verified hardware behavior.

## Reconstruction order

1. Inventory current DRM, KMS, Session and display API crates.
2. Identify duplicate output state and assign one authoritative owner.
3. Define output identity, capability and configuration contracts.
4. Connect KMS lifecycle and completion events to display policy.
5. Define renderer-neutral output and scene contracts.
6. Integrate the reconstructed compositor and unified Settings UI.

No active compositor presenter, GLES path or end-to-end display pipeline is claimed in the current repository. Verification is deferred until the architecture phase is complete and explicitly authorized.
