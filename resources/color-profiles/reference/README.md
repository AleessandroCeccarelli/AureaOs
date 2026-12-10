<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Reference and working-space profiles

Store standard ICC working/reference spaces here, not monitor calibration profiles.

Examples may include Adobe RGB (1998) and sRGB, subject to verified source, exact profile identity, and redistribution license. These profiles describe color spaces; they do not characterize an arbitrary physical panel.

A reference profile must never be selected automatically as a monitor's display calibration solely because no monitor-specific profile was found. Add a same-basename `.toml` sidecar using `../PROFILE-METADATA.template.toml`.
