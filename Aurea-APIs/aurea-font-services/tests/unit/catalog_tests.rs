// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-font-services/src/catalog.rs.
use super::*;
    use crate::face::{FontFaceStyle, FontWeight};

    fn info(id: u64, family: &str, weight: u16) -> FontFaceInfo {
        FontFaceInfo {
            id: FontFaceId(id),
            family: family.to_owned(),
            style_name: "Regular".to_owned(),
            style: FontFaceStyle::Normal,
            weight: FontWeight(weight),
            source_id: format!("aurea-test-{id}"),
            face_index: 0,
        }
    }

    #[test]
    fn catalog_requires_a_primary_face() {
        let catalog = FontCatalogBuilder::new(CatalogGeneration(1)).build();
        assert_eq!(catalog.unwrap_err(), FontServiceError::CatalogUnavailable);
    }

    #[test]
    fn catalog_rejects_duplicate_face_ids() {
        let mut builder = FontCatalogBuilder::new(CatalogGeneration(1));
        builder
            .add_face(info(1, "Aurea Sans", 400), Arc::from([1_u8, 2]), true)
            .unwrap();
        let error = builder.add_face(info(1, "Aurea Serif", 400), Arc::from([3_u8]), false);
        assert_eq!(error.unwrap_err(), FontServiceError::DuplicateFaceId);
    }

    #[test]
    fn catalog_matches_family_and_nearest_weight_deterministically() {
        let mut builder = FontCatalogBuilder::new(CatalogGeneration(7));
        builder
            .add_face(info(1, "Aurea Sans", 400), Arc::from([1_u8]), true)
            .unwrap();
        builder
            .add_face(info(2, "Aurea Sans", 700), Arc::from([2_u8]), false)
            .unwrap();
        builder
            .add_face(info(3, "Aurea Serif", 500), Arc::from([3_u8]), false)
            .unwrap();
        let catalog = builder.build().unwrap();

        let selected = catalog
            .match_face(&FontRequest {
                family: Some("aurea sans".to_owned()),
                weight: Some(FontWeight(650)),
                ..FontRequest::default()
            })
            .unwrap();

        assert_eq!(selected.info().id, FontFaceId(2));
        assert_eq!(catalog.generation(), CatalogGeneration(7));
    }

    #[test]
    fn fallback_never_claims_unverified_cluster_coverage() {
        let mut builder = FontCatalogBuilder::new(CatalogGeneration(1));
        builder
            .add_face(info(1, "Aurea Sans", 400), Arc::from([1_u8]), true)
            .unwrap();
        let catalog = builder.build().unwrap();
        let request = FallbackRequest {
            grapheme: "👩‍💻",
            language: Some("en"),
            script: None,
            emoji_presentation: true,
        };

        let result = catalog
            .fallback_for_cluster(&request, MissingGlyphPolicy::UsePrimaryMissingGlyph)
            .unwrap();
        assert_eq!(result.coverage, CoverageStatus::Unverified);
        assert_eq!(result.face.unwrap().info().id, FontFaceId(1));
    }

    struct TestCoverage {
        covered_face: FontFaceId,
    }

    impl FontCoverageProvider for TestCoverage {
        fn coverage(
            &self,
            _catalog: &FontCatalog,
            face_id: FontFaceId,
            grapheme: &str,
        ) -> FontServiceResult<CoverageStatus> {
            Ok(if grapheme == "👩‍💻" && face_id == self.covered_face {
                CoverageStatus::Covered
            } else {
                CoverageStatus::Missing
            })
        }
    }

    #[test]
    fn fallback_checks_the_complete_grapheme_and_uses_verified_face() {
        let mut builder = FontCatalogBuilder::new(CatalogGeneration(2));
        builder
            .add_face(info(1, "Aurea Sans", 400), Arc::from([1_u8]), true)
            .unwrap();
        builder
            .add_face(info(2, "Aurea Emoji", 400), Arc::from([2_u8]), false)
            .unwrap();
        let catalog = builder.build().unwrap();
        let request = FallbackRequest {
            grapheme: "👩‍💻",
            language: Some("en"),
            script: None,
            emoji_presentation: true,
        };

        let result = catalog
            .fallback_for_cluster_with(
                &request,
                MissingGlyphPolicy::ReportMissing,
                &TestCoverage {
                    covered_face: FontFaceId(2),
                },
            )
            .unwrap();

        assert_eq!(result.coverage, CoverageStatus::Covered);
        assert_eq!(result.face.unwrap().info().id, FontFaceId(2));
    }

    #[test]
    fn fallback_reports_missing_when_every_face_lacks_the_cluster() {
        let mut builder = FontCatalogBuilder::new(CatalogGeneration(2));
        builder
            .add_face(info(1, "Aurea Sans", 400), Arc::from([1_u8]), true)
            .unwrap();
        let catalog = builder.build().unwrap();
        let request = FallbackRequest {
            grapheme: "🫠",
            language: None,
            script: None,
            emoji_presentation: true,
        };

        let result = catalog
            .fallback_for_cluster_with(
                &request,
                MissingGlyphPolicy::ReportMissing,
                &TestCoverage {
                    covered_face: FontFaceId(99),
                },
            )
            .unwrap();

        assert_eq!(result.coverage, CoverageStatus::Missing);
        assert!(result.face.is_none());
    }

    #[test]
    fn fallback_rejects_empty_graphemes() {
        let mut builder = FontCatalogBuilder::new(CatalogGeneration(1));
        builder
            .add_face(info(1, "Aurea Sans", 400), Arc::from([1_u8]), true)
            .unwrap();
        let catalog = builder.build().unwrap();
        let request = FallbackRequest {
            grapheme: "",
            language: None,
            script: None,
            emoji_presentation: false,
        };

        assert_eq!(
            catalog
                .fallback_for_cluster_with(
                    &request,
                    MissingGlyphPolicy::ReportMissing,
                    &TestCoverage {
                        covered_face: FontFaceId(1)
                    },
                )
                .unwrap_err(),
            FontServiceError::EmptyGrapheme,
        );
    }

    struct FailingCoverage;

    impl FontCoverageProvider for FailingCoverage {
        fn coverage(
            &self,
            _catalog: &FontCatalog,
            _face_id: FontFaceId,
            _grapheme: &str,
        ) -> FontServiceResult<CoverageStatus> {
            Err(FontServiceError::ResourceLimit)
        }
    }

    #[test]
    fn fallback_propagates_provider_resource_errors() {
        let mut builder = FontCatalogBuilder::new(CatalogGeneration(1));
        builder
            .add_face(info(1, "Aurea Sans", 400), Arc::from([1_u8]), true)
            .unwrap();
        let catalog = builder.build().unwrap();
        let request = FallbackRequest {
            grapheme: "A",
            language: Some("en"),
            script: Some("Latn"),
            emoji_presentation: false,
        };

        assert_eq!(
            catalog
                .fallback_for_cluster_with(
                    &request,
                    MissingGlyphPolicy::ReportMissing,
                    &FailingCoverage,
                )
                .unwrap_err(),
            FontServiceError::ResourceLimit,
        );
    }

    #[test]
    fn omitted_family_matches_weight_only_within_primary_family() {
        let mut builder = FontCatalogBuilder::new(CatalogGeneration(9));
        builder
            .add_face(info(1, "Aurea Sans", 400), Arc::from([1_u8]), true)
            .unwrap();
        builder
            .add_face(info(2, "Aurea Sans", 700), Arc::from([2_u8]), false)
            .unwrap();
        builder
            .add_face(info(3, "Aurea Emoji", 650), Arc::from([3_u8]), false)
            .unwrap();
        let catalog = builder.build().unwrap();

        let selected = catalog
            .match_face(&FontRequest {
                weight: Some(FontWeight(650)),
                ..FontRequest::default()
            })
            .unwrap();

        assert_eq!(selected.info().id, FontFaceId(2));
    }
