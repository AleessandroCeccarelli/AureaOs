<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Color Profile Archive

Canonical source archive for ICC color profiles maintained, reviewed, or deliberately redistributed by AureaOS.

This directory is a **source collection**, not the compositor's live profile store. Profiles placed here are not automatically installed, assigned to displays, or applied to rendered frames.

## Collection layout

Keep profiles grouped by their actual purpose:

- `display/` — ICC profiles made for a specific monitor or display model. Keep the original vendor/calibration profile unchanged.
- `aurea/` — first-party AureaOS display profiles, only when a real, documented profile has been created and reviewed.
- `reference/` — standard color-space profiles used as working/reference spaces (for example Adobe RGB). These are not automatically valid calibration profiles for an arbitrary physical monitor.

Use the original `.icc` or `.icm` file extension. Do not rename a profile to imply a different display, calibration state, or color space.

## Required provenance for every profile

Each added profile must have a matching sidecar metadata file named after it, using the `.toml` extension. Record:

- profile filename and SHA-256 checksum;
- human-readable profile name and ICC device class;
- color space and connection space;
- intended use and, for display profiles, the exact supported monitor identity;
- source/vendor and download or creation provenance;
- license, redistribution permission, and any required attribution;
- date acquired or generated and review status.

For monitor-specific profiles, identify the display using stable evidence such as EDID manufacturer, product code and serial number when available. Do not match by a transient DRM connector name or runtime output ID alone. Never claim an EDID match unless the mapping has been verified.

## Admission rules

1. Preserve the upstream profile bytes; do not silently edit or regenerate vendor profiles.
2. Validate every ICC file with AureaOS's bounded ICC parser before accepting it.
3. Verify licensing and redistribution rights before committing third-party profiles.
4. Keep monitor display profiles separate from generic working-space profiles.
5. Adobe RGB is a reference color space, **not** a universal monitor calibration profile. Its presence here must not cause it to be assigned blindly to an unknown display.
6. Do not add placeholder, fabricated, empty, or mislabeled ICC binaries. The archive starts empty until genuine profiles are reviewed.
7. Keep this archive separate from the runtime content-addressed profile store managed by `aurea-color`.

## Current status

The archive structure and admission policy are established. No ICC profile binaries are included yet. Automatic monitor-to-profile matching, default-profile selection at display discovery/hotplug, installation provisioning, and end-to-end ICC transformation in the GLES presentation path remain separate integration tasks.
