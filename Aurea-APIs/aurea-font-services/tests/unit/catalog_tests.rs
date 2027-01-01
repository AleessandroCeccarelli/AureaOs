// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-font-services/src/catalog.rs.
use super::*;
use crate::face::{FontEmojiSupport, FontFaceStyle, FontWeight};

#[test]
fn platform_face_registry_reuses_ids_for_repeated_source_keys() {
    let first_key =
        crate::face::FontFaceSourceKey::new("file:///usr/share/fonts/example/regular.ttf", 0)
            .unwrap();
    let second_key =
        crate::face::FontFaceSourceKey::new("file:///usr/share/fonts/example/collection.ttc", 1)
            .unwrap();

    let mut registry = crate::face::FontFaceIdRegistry::new();
    let first_id = registry.resolve(first_key.clone()).unwrap();
    let second_id = registry.resolve(second_key.clone()).unwrap();

    assert_eq!(registry.resolve(first_key).unwrap(), first_id);
    assert_eq!(registry.resolve(second_key).unwrap(), second_id);
    assert_ne!(first_id, second_id);
    assert!(first_id.0 >= crate::face::FontFaceIdRegistry::PLATFORM_ID_START);
}

#[test]
fn retained_platform_registry_preserves_ids_when_enumeration_order_changes() {
    let alpha = crate::face::FontFaceSourceKey::new("file:///fonts/alpha.ttf", 0).unwrap();
    let beta = crate::face::FontFaceSourceKey::new("file:///fonts/beta.ttf", 0).unwrap();

    let mut first_refresh = crate::face::FontFaceIdRegistry::new();
    let alpha_id = first_refresh.resolve(alpha.clone()).unwrap();
    let beta_id = first_refresh.resolve(beta.clone()).unwrap();

    let mut next_refresh = first_refresh.clone();
    assert_eq!(next_refresh.resolve(beta).unwrap(), beta_id);
    assert_eq!(next_refresh.resolve(alpha).unwrap(), alpha_id);
    assert_eq!(next_refresh.len(), 2);
}

#[test]
fn platform_source_key_rejects_empty_identity() {
    assert!(crate::face::FontFaceSourceKey::new("  ", 0).is_none());
}

fn info(id: u64, family: &str, weight: u16) -> FontFaceInfo {
    FontFaceInfo {
        id: FontFaceId(id),
        family: family.to_owned(),
        style_name: "Regular".to_owned(),
        style: FontFaceStyle::Normal,
        weight: FontWeight(weight),
        emoji_support: FontEmojiSupport::Unspecified,
        source_id: format!("aurea-test-{id}"),
        upstream_url: None,
        license_id: None,
        license_path: None,
        variation_axes: Vec::new(),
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
fn catalog_rejects_duplicate_source_face_identity_even_with_different_ids() {
    let mut builder = FontCatalogBuilder::new(CatalogGeneration(1));
    let mut primary = info(1, "Aurea Sans", 400);
    primary.source_id = "fontconfig:file:///usr/share/fonts/aurea/aurea.ttf".to_owned();
    primary.face_index = 0;
    builder
        .add_face(primary, Arc::from([1_u8, 2]), true)
        .unwrap();

    let mut duplicate = info(2, "Aurea Sans Alias", 400);
    duplicate.source_id = "fontconfig:file:///usr/share/fonts/aurea/aurea.ttf".to_owned();
    duplicate.face_index = 0;
    let error = builder.add_face(duplicate, Arc::from([3_u8]), false);

    assert_eq!(error.unwrap_err(), FontServiceError::DuplicateSourceFace);
}

#[test]
fn distinct_faces_in_one_collection_share_source_but_not_face_index() {
    let mut builder = FontCatalogBuilder::new(CatalogGeneration(1));
    let mut primary = info(1, "Aurea Sans", 400);
    primary.source_id = "fontconfig:file:///usr/share/fonts/aurea/collection.ttc".to_owned();
    primary.face_index = 0;
    builder
        .add_face(primary, Arc::from([1_u8, 2]), true)
        .unwrap();

    let mut second = info(2, "Aurea Serif", 400);
    second.source_id = "fontconfig:file:///usr/share/fonts/aurea/collection.ttc".to_owned();
    second.face_index = 1;
    builder.add_face(second, Arc::from([3_u8]), false).unwrap();

    assert_eq!(builder.faces.len(), 2);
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
fn catalog_primary_view_prefers_selected_face_for_text_without_mutating_snapshot() {
    let mut builder = FontCatalogBuilder::new(CatalogGeneration(8));
    builder
        .add_face(info(1, "Aurea Sans", 400), Arc::from([1_u8]), true)
        .unwrap();
    builder
        .add_face(info(2, "Aurea Serif", 400), Arc::from([2_u8]), false)
        .unwrap();
    let catalog = builder.build().unwrap();
    let selected = catalog.with_primary_face(FontFaceId(2)).unwrap();

    let request = FallbackRequest {
        grapheme: "A",
        language: None,
        script: Some("Latn"),
        emoji_presentation: false,
    };
    let result = selected
        .fallback_for_cluster_with(
            &request,
            MissingGlyphPolicy::ReportMissing,
            &EveryFaceCovered,
        )
        .unwrap();

    assert_eq!(result.face.unwrap().info().id, FontFaceId(2));
    assert_eq!(catalog.primary_face().unwrap().info().id, FontFaceId(1));
    assert_eq!(selected.primary_face().unwrap().info().id, FontFaceId(2));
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

struct EveryFaceCovered;

impl FontCoverageProvider for EveryFaceCovered {
    fn coverage(
        &self,
        _catalog: &FontCatalog,
        _face_id: FontFaceId,
        _grapheme: &str,
    ) -> FontServiceResult<CoverageStatus> {
        Ok(CoverageStatus::Covered)
    }
}

#[test]
fn emoji_presentation_prefers_curated_color_face_without_changing_text_order() {
    let mut builder = FontCatalogBuilder::new(CatalogGeneration(3));
    builder
        .add_face(info(1, "Aurea Sans", 400), Arc::from([1_u8]), true)
        .unwrap();
    let mut color = info(5, "Aurea Color Emoji", 400);
    color.emoji_support = FontEmojiSupport::Color;
    builder
        .add_face(color, Arc::from([5_u8]), false)
        .unwrap();
    let catalog = builder.build().unwrap();

    let emoji_request = FallbackRequest {
        grapheme: "😀",
        language: Some("en"),
        script: None,
        emoji_presentation: true,
    };
    let emoji_result = catalog
        .fallback_for_cluster_with(
            &emoji_request,
            MissingGlyphPolicy::ReportMissing,
            &EveryFaceCovered,
        )
        .unwrap();
    assert_eq!(emoji_result.face.unwrap().info().id, FontFaceId(5));

    let text_request = FallbackRequest {
        emoji_presentation: false,
        ..emoji_request
    };
    let text_result = catalog
        .fallback_for_cluster_with(
            &text_request,
            MissingGlyphPolicy::ReportMissing,
            &EveryFaceCovered,
        )
        .unwrap();
    assert_eq!(text_result.face.unwrap().info().id, FontFaceId(1));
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

#[test]
fn family_inventory_exposes_every_distinct_family_in_deterministic_order() {
    let mut builder = FontCatalogBuilder::new(CatalogGeneration(11));
    builder
        .add_face(info(1, "Noto Sans", 400), Arc::from([1_u8]), true)
        .unwrap();
    builder
        .add_face(info(2, "Noto Sans", 700), Arc::from([2_u8]), false)
        .unwrap();
    builder
        .add_face(info(3, "Noto Color Emoji", 400), Arc::from([3_u8]), false)
        .unwrap();
    builder
        .add_face(info(4, "Noto Sans Math", 400), Arc::from([4_u8]), false)
        .unwrap();
    let catalog = builder.build().unwrap();

    assert_eq!(
        catalog.families(),
        vec![
            "Noto Color Emoji".to_owned(),
            "Noto Sans".to_owned(),
            "Noto Sans Math".to_owned()
        ]
    );
    assert_eq!(catalog.face_count(), 4);
}

#[test]
fn family_inventory_keeps_all_styles_and_weights_grouped() {
    let mut builder = FontCatalogBuilder::new(CatalogGeneration(12));
    builder
        .add_face(info(1, "Noto Sans", 400), Arc::from([1_u8]), true)
        .unwrap();
    let mut italic = info(2, "Noto Sans", 400);
    italic.style = FontFaceStyle::Italic;
    italic.style_name = "Italic".to_owned();
    builder.add_face(italic, Arc::from([2_u8]), false).unwrap();
    builder
        .add_face(info(3, "Noto Sans", 700), Arc::from([3_u8]), false)
        .unwrap();
    let catalog = builder.build().unwrap();

    let families = catalog.family_inventory();
    assert_eq!(families.len(), 1);
    assert_eq!(families[0].name, "Noto Sans");
    assert_eq!(families[0].faces.len(), 3);
    assert_eq!(families[0].faces[0].style, FontFaceStyle::Normal);
    assert_eq!(families[0].faces[0].weight, FontWeight(400));
    assert_eq!(families[0].faces[1].style, FontFaceStyle::Normal);
    assert_eq!(families[0].faces[1].weight, FontWeight(700));
    assert_eq!(families[0].faces[2].style, FontFaceStyle::Italic);
}

#[test]
fn matching_prefers_requested_style_before_weight_distance() {
    let mut builder = FontCatalogBuilder::new(CatalogGeneration(13));
    builder
        .add_face(info(1, "Noto Sans", 400), Arc::from([1_u8]), true)
        .unwrap();
    let mut italic = info(2, "Noto Sans", 400);
    italic.style = FontFaceStyle::Italic;
    italic.style_name = "Italic".to_owned();
    builder.add_face(italic, Arc::from([2_u8]), false).unwrap();
    builder
        .add_face(info(3, "Noto Sans", 700), Arc::from([3_u8]), false)
        .unwrap();
    let catalog = builder.build().unwrap();

    let selected = catalog
        .match_face(&FontRequest {
            style: Some(FontFaceStyle::Italic),
            weight: Some(FontWeight(700)),
            ..FontRequest::default()
        })
        .unwrap();
    assert_eq!(selected.info().id, FontFaceId(2));
}

#[test]
fn catalog_accepts_valid_variation_axis_metadata() {
    let mut face = info(1, "Noto Sans", 400);
    face.variation_axes.push(crate::face::FontVariationAxis {
        tag: *b"wght",
        minimum: 100 << 16,
        default: 400 << 16,
        maximum: 900 << 16,
    });
    let mut builder = FontCatalogBuilder::new(CatalogGeneration(21));
    builder.add_face(face, Arc::from([1_u8]), true).unwrap();
    let catalog = builder.build().unwrap();
    assert_eq!(
        catalog.primary_face().unwrap().info().variation_axes.len(),
        1
    );
}

#[test]
fn catalog_rejects_invalid_or_duplicate_variation_axes() {
    let mut invalid = info(1, "Noto Sans", 400);
    invalid.variation_axes.push(crate::face::FontVariationAxis {
        tag: *b"wght",
        minimum: 900 << 16,
        default: 400 << 16,
        maximum: 100 << 16,
    });
    let mut builder = FontCatalogBuilder::new(CatalogGeneration(22));
    assert_eq!(
        builder
            .add_face(invalid, Arc::from([1_u8]), true)
            .unwrap_err(),
        FontServiceError::InvalidFaceMetadata
    );

    let mut duplicate = info(2, "Noto Sans", 400);
    let axis = crate::face::FontVariationAxis {
        tag: *b"wght",
        minimum: 100 << 16,
        default: 400 << 16,
        maximum: 900 << 16,
    };
    duplicate.variation_axes = vec![axis, axis];
    let mut builder = FontCatalogBuilder::new(CatalogGeneration(23));
    assert_eq!(
        builder
            .add_face(duplicate, Arc::from([1_u8]), true)
            .unwrap_err(),
        FontServiceError::InvalidFaceMetadata
    );
}

#[test]
fn variation_coordinates_default_clamp_and_sort_by_face_axis_order() {
    let mut face = info(1, "Noto Sans", 400);
    face.variation_axes = vec![
        crate::face::FontVariationAxis {
            tag: *b"wght",
            minimum: 100 << 16,
            default: 400 << 16,
            maximum: 900 << 16,
        },
        crate::face::FontVariationAxis {
            tag: *b"wdth",
            minimum: 75 << 16,
            default: 100 << 16,
            maximum: 125 << 16,
        },
    ];
    let mut builder = FontCatalogBuilder::new(CatalogGeneration(24));
    builder.add_face(face, Arc::from([1_u8]), true).unwrap();
    let catalog = builder.build().unwrap();

    let resolved = catalog
        .resolve_variation_coordinates(
            FontFaceId(1),
            &[crate::face::FontVariationCoordinate {
                tag: *b"wght",
                value: 1200 << 16,
            }],
        )
        .unwrap();

    assert_eq!(
        resolved,
        vec![
            crate::face::FontVariationCoordinate {
                tag: *b"wght",
                value: 900 << 16,
            },
            crate::face::FontVariationCoordinate {
                tag: *b"wdth",
                value: 100 << 16,
            },
        ]
    );
}

#[test]
fn variation_coordinate_resolution_rejects_unknown_and_duplicate_axes() {
    let mut face = info(1, "Noto Sans", 400);
    face.variation_axes.push(crate::face::FontVariationAxis {
        tag: *b"wght",
        minimum: 100 << 16,
        default: 400 << 16,
        maximum: 900 << 16,
    });
    let mut builder = FontCatalogBuilder::new(CatalogGeneration(25));
    builder.add_face(face, Arc::from([1_u8]), true).unwrap();
    let catalog = builder.build().unwrap();

    assert_eq!(
        catalog
            .resolve_variation_coordinates(
                FontFaceId(1),
                &[crate::face::FontVariationCoordinate {
                    tag: *b"opsz",
                    value: 12 << 16,
                }],
            )
            .unwrap_err(),
        FontServiceError::UnsupportedVariationAxis
    );
    assert_eq!(
        catalog
            .resolve_variation_coordinates(
                FontFaceId(1),
                &[
                    crate::face::FontVariationCoordinate {
                        tag: *b"wght",
                        value: 500 << 16,
                    },
                    crate::face::FontVariationCoordinate {
                        tag: *b"wght",
                        value: 600 << 16,
                    },
                ],
            )
            .unwrap_err(),
        FontServiceError::DuplicateVariationAxis
    );
}

#[test]
fn catalog_builder_rejects_excessive_face_count() {
    let mut builder = FontCatalogBuilder::new(CatalogGeneration(31));
    for id in 1..=512 {
        builder
            .add_face(info(id, "Aurea Sans", 400), Arc::from([1_u8]), id == 1)
            .unwrap();
    }

    assert_eq!(
        builder
            .add_face(info(513, "Aurea Sans", 400), Arc::from([1_u8]), false)
            .unwrap_err(),
        FontServiceError::ResourceLimit
    );
}

struct InvalidFontSource;

impl FontCatalogSource for InvalidFontSource {
    fn enumerate_faces(
        &self,
        visit: &mut dyn FnMut(FontSourceFace) -> FontServiceResult<()>,
    ) -> FontServiceResult<usize> {
        visit(FontSourceFace {
            info: info(77, "External Font", 400),
            bytes: Arc::from([0_u8, 1, 2, 3]),
            primary: false,
        })?;
        Ok(1)
    }
}

#[test]
fn source_ingestion_is_transactional_when_a_face_is_invalid() {
    let mut builder = FontCatalogBuilder::new(CatalogGeneration(41));
    builder
        .add_face(info(1, "Aurea Sans", 400), Arc::from([1_u8]), true)
        .unwrap();

    assert!(builder.add_source(&InvalidFontSource).is_err());
    assert_eq!(builder.faces.len(), 1);
    assert_eq!(builder.primary, Some(FontFaceId(1)));
    assert_eq!(builder.total_bytes, 1);
}

#[test]
fn platform_registry_snapshot_round_trip_preserves_ids_and_allocator() {
    let alpha = crate::face::FontFaceSourceKey::new("file:///fonts/alpha.ttf", 0).unwrap();
    let beta = crate::face::FontFaceSourceKey::new("file:///fonts/beta.ttc", 2).unwrap();

    let mut original = crate::face::FontFaceIdRegistry::new();
    let alpha_id = original.resolve(alpha.clone()).unwrap();
    let beta_id = original.resolve(beta.clone()).unwrap();

    let snapshot = original
        .entries()
        .map(|(key, id)| (key.clone(), id))
        .collect::<Vec<_>>();
    let mut restored = crate::face::FontFaceIdRegistry::from_entries(snapshot).unwrap();

    assert_eq!(restored.resolve(alpha).unwrap(), alpha_id);
    assert_eq!(restored.resolve(beta).unwrap(), beta_id);

    let gamma = crate::face::FontFaceSourceKey::new("file:///fonts/gamma.ttf", 0).unwrap();
    let gamma_id = restored.resolve(gamma).unwrap();
    assert!(gamma_id.0 > alpha_id.0.max(beta_id.0));
    assert_eq!(restored.len(), 3);
}

#[test]
fn platform_registry_snapshot_rejects_duplicate_ids_and_sources() {
    use crate::face::{FontFaceId, FontFaceIdRegistry, FontFaceSourceKey};

    let alpha = FontFaceSourceKey::new("file:///fonts/alpha.ttf", 0).unwrap();
    let beta = FontFaceSourceKey::new("file:///fonts/beta.ttf", 0).unwrap();
    let start = FontFaceIdRegistry::PLATFORM_ID_START;

    assert_eq!(
        FontFaceIdRegistry::from_entries([
            (alpha.clone(), FontFaceId(start)),
            (beta, FontFaceId(start)),
        ])
        .unwrap_err(),
        crate::face::FontFaceIdentityError::InvalidSnapshot
    );

    assert_eq!(
        FontFaceIdRegistry::from_entries([
            (alpha.clone(), FontFaceId(start)),
            (alpha, FontFaceId(start + 1)),
        ])
        .unwrap_err(),
        crate::face::FontFaceIdentityError::InvalidSnapshot
    );
}

#[test]
fn platform_registry_snapshot_rejects_curated_id_namespace() {
    use crate::face::{FontFaceId, FontFaceIdRegistry, FontFaceSourceKey};

    let key = FontFaceSourceKey::new("file:///fonts/alpha.ttf", 0).unwrap();
    assert_eq!(
        FontFaceIdRegistry::from_entries([(key, FontFaceId(7))]).unwrap_err(),
        crate::face::FontFaceIdentityError::InvalidSnapshot
    );
}
