// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Intersection of monitor HDR declarations and verified DRM link support.

use aurea_desktop_api::display::DisplayHdrCapabilities;

use super::edid_hdr::EdidHdrCapabilities;

/// HDR signal features verified for the active connector-to-display path.
///
/// These flags must come from DRM/KMS capability discovery and successful
/// validation of the active output configuration. They must never be copied
/// from EDID: EDID describes the sink, not the GPU or transport path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DrmHdrLinkCapabilities {
    bt2020: bool,
    pq: bool,
    hlg: bool,
    static_metadata_type_1: bool,
}

impl DrmHdrLinkCapabilities {
    /// Creates link evidence from capabilities independently verified by KMS.
    pub const fn verified(bt2020: bool, pq: bool, hlg: bool, static_metadata_type_1: bool) -> Self {
        Self {
            bt2020,
            pq,
            hlg,
            static_metadata_type_1,
        }
    }

    /// Returns the conservative intersection for the connected sink and link.
    ///
    /// A feature is enabled only when both the monitor and the active link
    /// advertise it. Unknown or unverified link support remains disabled.
    pub fn intersect(self, sink: EdidHdrCapabilities) -> DisplayHdrCapabilities {
        let supports_bt2020 = self.bt2020 && sink.supports_bt2020();
        let supports_pq = self.pq && sink.supports_pq();
        let supports_hlg = self.hlg && sink.supports_hlg();
        let supports_static_metadata =
            self.static_metadata_type_1 && sink.supports_static_metadata_type_1();

        DisplayHdrCapabilities {
            supports_bt2020,
            supports_pq,
            supports_hlg,
            // scRGB is deliberately not inferred from EDID or link presence.
            // It will be enabled only after the complete linear-output path
            // and sink acceptance are independently represented here.
            supports_scrgb: false,
            supports_static_metadata,
            min_luminance_millinit: sink.min_luminance_millinit(),
            max_luminance_millinit: sink.max_luminance_millinit(),
            max_frame_average_luminance_millinit: sink.max_frame_average_luminance_millinit(),
        }
    }
}

