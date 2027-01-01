// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{collections::BTreeMap, sync::Arc};

use crate::{
    error::{FontServiceError, FontServiceResult},
    face::{
        CatalogGeneration, FontFaceHandle, FontFaceId, FontFaceInfo, FontFaceStyle,
        FontVariationCoordinate,
    },
    fallback::{
        CoverageStatus, FallbackRequest, FallbackResult, FontCoverageProvider, FontRequest,
        MissingGlyphPolicy,
    },
};

/// One selectable family and all of its available style/weight faces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFamilyInfo {
    pub name: String,
    pub faces: Vec<FontFaceInfo>,
}

/// Immutable catalog snapshot shared by compositor, shell and applications.
#[derive(Debug, Clone)]
pub struct FontCatalog {
    pub(super) generation: CatalogGeneration,
    pub(super) faces: Arc<BTreeMap<FontFaceId, FontFaceHandle>>,
    pub(super) primary: Option<FontFaceId>,
}

impl FontCatalog {
    pub fn generation(&self) -> CatalogGeneration {
        self.generation
    }

    pub fn face(&self, id: FontFaceId) -> Option<FontFaceHandle> {
        self.faces.get(&id).cloned()
    }

    pub fn faces(&self) -> impl Iterator<Item = &FontFaceInfo> {
        self.faces.values().map(|face| face.info())
    }

    /// Returns every distinct family with its complete available face list.
    ///
    /// Family and face ordering is deterministic. Settings can expose every
    /// family and its styles/weights without losing the underlying face IDs.
    pub fn family_inventory(&self) -> Vec<FontFamilyInfo> {
        let mut grouped = BTreeMap::<String, Vec<FontFaceInfo>>::new();
        for face in self.faces.values() {
            grouped
                .entry(face.info().family.to_lowercase())
                .or_default()
                .push(face.info().clone());
        }
        let mut families = grouped
            .into_values()
            .map(|mut faces| {
                faces.sort_by_key(|face| (face.style, face.weight, face.id));
                FontFamilyInfo {
                    name: faces[0].family.clone(),
                    faces,
                }
            })
            .collect::<Vec<_>>();
        families.sort_by(|left, right| {
            left.name
                .to_lowercase()
                .cmp(&right.name.to_lowercase())
                .then_with(|| left.name.cmp(&right.name))
        });
        families
    }

    /// Returns every distinct family name in deterministic order.
    pub fn families(&self) -> Vec<String> {
        self.family_inventory()
            .into_iter()
            .map(|family| family.name)
            .collect()
    }

    /// Number of individual font faces in this immutable catalog snapshot.
    pub fn face_count(&self) -> usize {
        self.faces.len()
    }

    pub fn primary_face(&self) -> Option<FontFaceHandle> {
        self.primary.and_then(|id| self.face(id))
    }

    /// Creates a lightweight immutable view that uses the requested face as
    /// its preferred primary without copying font bytes or changing this
    /// catalog generation.
    pub fn with_primary_face(&self, face_id: FontFaceId) -> FontServiceResult<Self> {
        if !self.faces.contains_key(&face_id) {
            return Err(FontServiceError::FaceUnavailable);
        }
        let mut view = self.clone();
        view.primary = Some(face_id);
        Ok(view)
    }

    /// Resolves requested variation coordinates against one catalog face.
    ///
    /// Every supported axis is returned: unspecified axes use their declared
    /// defaults, requested values are clamped to the supported range, and
    /// unknown or duplicate tags are rejected. This keeps renderer cache keys
    /// deterministic and prevents invalid coordinates reaching a backend.
    pub fn resolve_variation_coordinates(
        &self,
        face_id: FontFaceId,
        requested: &[FontVariationCoordinate],
    ) -> FontServiceResult<Vec<FontVariationCoordinate>> {
        let face = self
            .faces
            .get(&face_id)
            .ok_or(FontServiceError::FaceUnavailable)?;
        let mut requested_by_tag = BTreeMap::new();
        for coordinate in requested {
            if requested_by_tag
                .insert(coordinate.tag, coordinate.value)
                .is_some()
            {
                return Err(FontServiceError::DuplicateVariationAxis);
            }
        }

        let supported = face
            .info()
            .variation_axes
            .iter()
            .map(|axis| axis.tag)
            .collect::<std::collections::BTreeSet<_>>();
        if requested_by_tag.keys().any(|tag| !supported.contains(tag)) {
            return Err(FontServiceError::UnsupportedVariationAxis);
        }

        Ok(face
            .info()
            .variation_axes
            .iter()
            .map(|axis| FontVariationCoordinate {
                tag: axis.tag,
                value: requested_by_tag
                    .get(&axis.tag)
                    .copied()
                    .map_or(axis.default, |value| axis.clamp(value)),
            })
            .collect())
    }

    /// Deterministic family/weight matching. An omitted family means the
    /// primary face's family, never an arbitrary cross-family weight match.
    pub fn match_face(&self, request: &FontRequest) -> Option<FontFaceHandle> {
        let default_family = self.primary_face().map(|face| face.info().family.clone());
        let family = request.family.as_deref().or(default_family.as_deref());

        let candidates = self.faces.values().filter(|face| {
            family.is_none_or(|family| face.info().family.eq_ignore_ascii_case(family))
        });

        candidates
            .min_by_key(|face| {
                let style_penalty = match request.style {
                    Some(style) if face.info().style == style => 0_u8,
                    Some(FontFaceStyle::Normal) if face.info().style == FontFaceStyle::Italic => 2,
                    Some(_) if face.info().style == FontFaceStyle::Normal => 1,
                    Some(_) => 2,
                    None if face.info().style == FontFaceStyle::Normal => 0,
                    None => 1,
                };
                let weight_distance = request
                    .weight
                    .map_or(0, |weight| face.info().weight.0.abs_diff(weight.0));
                (style_penalty, weight_distance, face.info().id)
            })
            .cloned()
    }

    /// Conservative fallback while no shaping-aware provider is configured.
    /// Coverage remains explicitly unverified.
    pub fn fallback_for_cluster(
        &self,
        request: &FallbackRequest<'_>,
        policy: MissingGlyphPolicy,
    ) -> FontServiceResult<FallbackResult> {
        self.fallback_for_cluster_with(request, policy, &UnverifiedCoverage)
    }

    /// Resolve a complete grapheme against deterministic catalog candidates.
    /// Only confirmed complete-cluster coverage selects a covering face.
    pub fn fallback_for_cluster_with(
        &self,
        request: &FallbackRequest<'_>,
        policy: MissingGlyphPolicy,
        coverage: &dyn FontCoverageProvider,
    ) -> FontServiceResult<FallbackResult> {
        if request.grapheme.is_empty() {
            return Err(FontServiceError::EmptyGrapheme);
        }

        let preferred_primary = self.primary;
        let mut candidates = self.faces.values().collect::<Vec<_>>();
        candidates.sort_by_key(|face| {
            let emoji_priority = match (request.emoji_presentation, face.info().emoji_support) {
                (true, crate::face::FontEmojiSupport::Color) => 0_u8,
                (true, crate::face::FontEmojiSupport::Monochrome) => 1,
                (true, crate::face::FontEmojiSupport::Unspecified) => 2,
                (false, crate::face::FontEmojiSupport::Unspecified) => 0,
                (false, crate::face::FontEmojiSupport::Monochrome) => 1,
                (false, crate::face::FontEmojiSupport::Color) => 2,
            };
            let primary_priority = u8::from(Some(face.info().id) != preferred_primary);
            (emoji_priority, primary_priority, face.info().id)
        });

        let mut saw_unverified = false;
        for face in candidates {
            match coverage.coverage(self, face.info().id, request.grapheme)? {
                CoverageStatus::Covered => {
                    return Ok(FallbackResult {
                        face: Some(face.clone()),
                        coverage: CoverageStatus::Covered,
                    });
                }
                CoverageStatus::Unverified => saw_unverified = true,
                CoverageStatus::Missing => {}
            }
        }

        let status = if saw_unverified {
            CoverageStatus::Unverified
        } else {
            CoverageStatus::Missing
        };
        let face = match policy {
            MissingGlyphPolicy::ReportMissing => None,
            MissingGlyphPolicy::UsePrimaryMissingGlyph => self.primary_face(),
        };
        Ok(FallbackResult {
            face,
            coverage: status,
        })
    }
}

struct UnverifiedCoverage;

impl FontCoverageProvider for UnverifiedCoverage {
    fn coverage(
        &self,
        _catalog: &FontCatalog,
        _face_id: FontFaceId,
        _grapheme: &str,
    ) -> FontServiceResult<CoverageStatus> {
        Ok(CoverageStatus::Unverified)
    }
}
