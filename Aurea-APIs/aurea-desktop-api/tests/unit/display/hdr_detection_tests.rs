// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-desktop-api/src/display/hdr_detection.rs.
use super::{
        DisplayHdrCapabilityResolver, DisplayHdrCapabilitySource, DisplayHdrManualOverride,
        HdrSinkDeclaration,
    };
    use crate::display::hdr::DisplayHdrCapabilities;

    fn hdr_capabilities() -> DisplayHdrCapabilities {
        DisplayHdrCapabilities {
            supports_bt2020: true,
            supports_pq: true,
            supports_hlg: true,
            supports_scrgb: false,
            supports_static_metadata: true,
            min_luminance_millinit: Some(50),
            max_luminance_millinit: Some(1_000_000),
            max_frame_average_luminance_millinit: Some(400_000),
        }
    }

    #[test]
    fn advertised_capabilities_require_a_verified_link() {
        let result = DisplayHdrCapabilityResolver::resolve(
            HdrSinkDeclaration::Advertised,
            hdr_capabilities(),
            Some(hdr_capabilities()),
            None,
        );
        assert_eq!(result.source, DisplayHdrCapabilitySource::Automatic);
        assert!(result.capabilities.supports_hdr10());
    }

    #[test]
    fn missing_metadata_is_not_treated_as_proof_of_sdr_or_hdr() {
        let result = DisplayHdrCapabilityResolver::resolve(
            HdrSinkDeclaration::NotAdvertised,
            DisplayHdrCapabilities::default(),
            Some(hdr_capabilities()),
            None,
        );
        assert_eq!(result.source, DisplayHdrCapabilitySource::NeedsReview);
        assert!(result.needs_manual_review());
        assert!(!result.capabilities.supports_any_hdr());
    }

    #[test]
    fn incomplete_declaration_can_be_recovered_by_confirmed_override() {
        let result = DisplayHdrCapabilityResolver::resolve(
            HdrSinkDeclaration::Incomplete,
            DisplayHdrCapabilities::default(),
            Some(hdr_capabilities()),
            Some(DisplayHdrManualOverride {
                capabilities: hdr_capabilities(),
                confirmed: true,
            }),
        );
        assert_eq!(result.source, DisplayHdrCapabilitySource::Manual);
        assert!(result.capabilities.supports_hdr10());
    }

    #[test]
    fn unconfirmed_override_never_enables_hdr() {
        let result = DisplayHdrCapabilityResolver::resolve(
            HdrSinkDeclaration::NotAdvertised,
            DisplayHdrCapabilities::default(),
            Some(hdr_capabilities()),
            Some(DisplayHdrManualOverride {
                capabilities: hdr_capabilities(),
                confirmed: false,
            }),
        );
        assert_eq!(result.source, DisplayHdrCapabilitySource::NeedsReview);
        assert!(!result.capabilities.supports_any_hdr());
    }

    #[test]
    fn manual_override_cannot_bypass_unverified_output_path() {
        let result = DisplayHdrCapabilityResolver::resolve(
            HdrSinkDeclaration::NotAdvertised,
            DisplayHdrCapabilities::default(),
            None,
            Some(DisplayHdrManualOverride {
                capabilities: hdr_capabilities(),
                confirmed: true,
            }),
        );
        assert_eq!(result.source, DisplayHdrCapabilitySource::LinkUnverified);
        assert!(!result.capabilities.supports_any_hdr());
    }

    #[test]
    fn manual_sink_claim_is_intersected_with_verified_link() {
        let mut link = hdr_capabilities();
        link.supports_pq = false;
        let result = DisplayHdrCapabilityResolver::resolve(
            HdrSinkDeclaration::Conflicting,
            DisplayHdrCapabilities::default(),
            Some(link),
            Some(DisplayHdrManualOverride {
                capabilities: hdr_capabilities(),
                confirmed: true,
            }),
        );
        assert_eq!(result.source, DisplayHdrCapabilitySource::Manual);
        assert!(!result.capabilities.supports_hdr10());
        assert!(result.capabilities.supports_hlg());
    }
