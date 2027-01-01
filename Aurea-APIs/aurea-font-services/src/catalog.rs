// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{collections::BTreeMap, fs, io::Read, path::Path, sync::Arc};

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
    manifest::AUREA_FONT_MANIFEST,
    open_type::read_variation_axes,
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
    generation: CatalogGeneration,
    faces: Arc<BTreeMap<FontFaceId, FontFaceHandle>>,
    primary: Option<FontFaceId>,
}

impl FontCatalog {
    /// Loads only the repository-managed font inventory.
    ///
    /// Optional manifest faces are skipped when absent; the primary face is
    /// mandatory. Use `load_with_source` when the platform inventory must be
    /// included in the same immutable snapshot.
    pub fn load_curated(root: &Path, generation: CatalogGeneration) -> FontServiceResult<Self> {
        let mut builder = FontCatalogBuilder::new(generation);
        Self::add_curated_faces(root, &mut builder)?;
        builder.build()
    }

    /// Builds one catalog snapshot from the curated manifest and a platform
    /// source such as Fontconfig.
    ///
    /// Curated faces are inserted first, preserving their manifest IDs and
    /// licensing metadata. The platform source then contributes only
    /// non-curated faces through the same bounded, transactional builder.
    /// Nothing is published until both inputs have completed successfully.
    pub fn load_with_source(
        root: &Path,
        generation: CatalogGeneration,
        source: &dyn FontCatalogSource,
    ) -> FontServiceResult<Self> {
        let mut builder = FontCatalogBuilder::new(generation);
        Self::add_curated_faces(root, &mut builder)?;
        builder.add_source(source)?;
        builder.build()
    }

    fn add_curated_faces(root: &Path, builder: &mut FontCatalogBuilder) -> FontServiceResult<()> {
        const MAX_FACE_BYTES: u64 = 64 * 1024 * 1024;
        const MAX_CATALOG_BYTES: u64 = 192 * 1024 * 1024;
        let mut total_bytes = 0_u64;

        for entry in AUREA_FONT_MANIFEST {
            let path = root.join(entry.relative_path);
            let metadata = match fs::metadata(&path) {
                Ok(metadata) => metadata,
                Err(_) if !entry.primary => continue,
                Err(_) => return Err(FontServiceError::FontSourceUnavailable),
            };
            let size = metadata.len();
            if size == 0 {
                if entry.primary {
                    return Err(FontServiceError::EmptyFontData);
                }
                continue;
            }
            if size > MAX_FACE_BYTES {
                if entry.primary {
                    return Err(FontServiceError::FontFileTooLarge);
                }
                continue;
            }
            total_bytes = total_bytes
                .checked_add(size)
                .ok_or(FontServiceError::CatalogBudgetExceeded)?;
            if total_bytes > MAX_CATALOG_BYTES {
                return Err(FontServiceError::CatalogBudgetExceeded);
            }
            let file = match fs::File::open(&path) {
                Ok(file) => file,
                Err(_) if !entry.primary => continue,
                Err(_) => return Err(FontServiceError::FontSourceUnavailable),
            };
            let mut bounded = file.take(MAX_FACE_BYTES + 1);
            let mut data = Vec::with_capacity(size as usize);
            if bounded.read_to_end(&mut data).is_err() {
                if entry.primary {
                    return Err(FontServiceError::FontSourceUnavailable);
                }
                continue;
            }
            if data.len() as u64 != size || data.len() as u64 > MAX_FACE_BYTES {
                if entry.primary {
                    return Err(FontServiceError::FontSourceUnavailable);
                }
                continue;
            }
            let bytes = Arc::<[u8]>::from(data);
            let mut info = entry.face_info();
            info.variation_axes = match read_variation_axes(&bytes, info.face_index) {
                Ok(axes) => axes,
                Err(_) if !entry.primary => continue,
                Err(error) => return Err(error),
            };
            builder.add_face(info, bytes, entry.primary)?;
        }
        Ok(())
    }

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
            (emoji_priority, face.info().id)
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

/// A face discovered by a platform or repository font source.
///
/// The source must provide a stable ID and source_id for the same underlying
/// face across refreshes. The shared builder re-reads OpenType variation axes
/// from the supplied bytes, so adapters cannot publish guessed axis metadata.
#[derive(Debug, Clone)]
pub struct FontSourceFace {
    pub info: FontFaceInfo,
    pub bytes: Arc<[u8]>,
    pub primary: bool,
}

/// Backend-neutral boundary implemented by bundled, system and user font sources.
///
/// Sources stream faces into the supplied visitor. They must not materialize an
/// unbounded inventory before the catalog can enforce its resource limits.
pub trait FontCatalogSource {
    fn enumerate_faces(
        &self,
        visit: &mut dyn FnMut(FontSourceFace) -> FontServiceResult<()>,
    ) -> FontServiceResult<usize>;
}

/// Builder used during bounded service initialization, never in a frame path.
///
/// The same limits apply to repository-managed and platform-discovered faces.
/// A platform adapter may enumerate system and per-user fonts, but it must
/// submit each validated face through this builder rather than bypassing the
/// catalog's resource budget.
#[derive(Debug, Default)]
pub struct FontCatalogBuilder {
    generation: Option<CatalogGeneration>,
    faces: BTreeMap<FontFaceId, FontFaceHandle>,
    primary: Option<FontFaceId>,
    total_bytes: u64,
}

const MAX_CATALOG_FACE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_CATALOG_TOTAL_BYTES: u64 = 192 * 1024 * 1024;
const MAX_CATALOG_FACES: usize = 512;

impl FontCatalogBuilder {
    pub fn new(generation: CatalogGeneration) -> Self {
        Self {
            generation: Some(generation),
            ..Self::default()
        }
    }

    /// Ingests one platform-discovered face and derives variable axes from its bytes.
    pub fn add_source_face(&mut self, mut face: FontSourceFace) -> FontServiceResult<()> {
        face.info.variation_axes = read_variation_axes(&face.bytes, face.info.face_index)?;
        self.add_face(face.info, face.bytes, face.primary)
    }

    /// Ingests a complete source transactionally before the caller builds and publishes a snapshot.
    /// On any enumeration or validation error, the existing builder remains unchanged.
    ///
    /// The visitor validates each face immediately, so source implementations
    /// cannot force the service to buffer an unbounded inventory.
    pub fn add_source(&mut self, source: &dyn FontCatalogSource) -> FontServiceResult<usize> {
        let mut staged = Self {
            generation: self.generation,
            faces: self.faces.clone(),
            primary: self.primary,
            total_bytes: self.total_bytes,
        };
        let mut added = 0_usize;
        let reported = source.enumerate_faces(&mut |face| {
            staged.add_source_face(face)?;
            added = added
                .checked_add(1)
                .ok_or(FontServiceError::ResourceLimit)?;
            Ok(())
        })?;
        if reported != added {
            return Err(FontServiceError::InvalidFaceMetadata);
        }
        *self = staged;
        Ok(added)
    }

    pub fn add_face(
        &mut self,
        info: FontFaceInfo,
        bytes: Arc<[u8]>,
        primary: bool,
    ) -> FontServiceResult<()> {
        if info.family.trim().is_empty() || info.source_id.trim().is_empty() {
            return Err(FontServiceError::InvalidFaceMetadata);
        }
        let provenance_fields = [
            info.upstream_url.as_deref(),
            info.license_id.as_deref(),
            info.license_path.as_deref(),
        ];
        let provenance_count = provenance_fields
            .iter()
            .filter(|field| field.is_some())
            .count();
        if provenance_count != 0
            && (provenance_count != provenance_fields.len()
                || !info
                    .upstream_url
                    .as_deref()
                    .is_some_and(|url| url.starts_with("https://"))
                || !info
                    .license_id
                    .as_deref()
                    .is_some_and(|license| !license.trim().is_empty())
                || !info
                    .license_path
                    .as_deref()
                    .is_some_and(|path| !path.trim().is_empty()))
        {
            return Err(FontServiceError::InvalidFaceMetadata);
        }
        if info.variation_axes.iter().any(|axis| !axis.is_valid()) {
            return Err(FontServiceError::InvalidFaceMetadata);
        }
        let mut axis_tags = std::collections::BTreeSet::new();
        if info
            .variation_axes
            .iter()
            .any(|axis| !axis_tags.insert(axis.tag))
        {
            return Err(FontServiceError::InvalidFaceMetadata);
        }
        if bytes.is_empty() {
            return Err(FontServiceError::EmptyFontData);
        }
        let face_bytes =
            u64::try_from(bytes.len()).map_err(|_| FontServiceError::FontFileTooLarge)?;
        if face_bytes > MAX_CATALOG_FACE_BYTES {
            return Err(FontServiceError::FontFileTooLarge);
        }
        if self.faces.len() >= MAX_CATALOG_FACES {
            return Err(FontServiceError::ResourceLimit);
        }
        let total_bytes = self
            .total_bytes
            .checked_add(face_bytes)
            .ok_or(FontServiceError::CatalogBudgetExceeded)?;
        if total_bytes > MAX_CATALOG_TOTAL_BYTES {
            return Err(FontServiceError::CatalogBudgetExceeded);
        }
        if primary && self.primary.is_some() {
            return Err(FontServiceError::MultiplePrimaryFaces);
        }
        if self.faces.contains_key(&info.id) {
            return Err(FontServiceError::DuplicateFaceId);
        }
        if self.faces.values().any(|face| {
            face.info().source_id == info.source_id && face.info().face_index == info.face_index
        }) {
            return Err(FontServiceError::DuplicateSourceFace);
        }
        let id = info.id;
        self.faces.insert(
            id,
            FontFaceHandle {
                info: Arc::new(info),
                bytes,
            },
        );
        if primary {
            self.primary = Some(id);
        }
        self.total_bytes = total_bytes;
        Ok(())
    }

    pub fn build(self) -> FontServiceResult<FontCatalog> {
        let generation = self
            .generation
            .ok_or(FontServiceError::CatalogUnavailable)?;
        if self.faces.is_empty() || self.primary.is_none() {
            return Err(FontServiceError::CatalogUnavailable);
        }
        Ok(FontCatalog {
            generation,
            faces: Arc::new(self.faces),
            primary: self.primary,
        })
    }
}

#[cfg(test)]
#[path = "../tests/unit/catalog_tests.rs"]
mod tests;
