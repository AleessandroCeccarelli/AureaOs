<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Monitor-specific display profiles

Store only genuine ICC display-class profiles intended for an identified physical monitor.

- Preserve the vendor or calibration-tool file unchanged.
- Add a same-basename `.toml` sidecar using `../PROFILE-METADATA.template.toml`.
- Record EDID manufacturer, product code and serial when available.
- Do not infer identity from connector names such as `HDMI-A-1`.
- Confirm redistribution rights before committing vendor-supplied bytes.

A profile in this directory is not automatically assigned merely because its model name resembles a connected monitor. Matching must use verified identity evidence.
