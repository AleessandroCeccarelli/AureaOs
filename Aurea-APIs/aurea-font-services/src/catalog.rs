// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{collections::BTreeMap, fs, io::Read, path::Path, sync::Arc};

use crate::{
    error::{FontServiceError, FontServiceResult},
    face::{CatalogGeneration, FontFaceHandle, FontFaceId, FontFaceInfo},
    fallback::{
        CoverageStatus, FallbackRequest, FallbackResult, FontCoverageProvider, FontRequest,
        MissingGlyphPolicy,
    },
    manifest::AUREA_FONT_MANIFEST,
};

/// Immutable catalog snapshot shared by compositor, shell and applications.
#[derive(Debug, Clone)]
pub struct FontCatalog {
    generation: CatalogGeneration,
    faces: Arc<BTreeMap<FontFaceId, FontFaceHandle>>,
    primary: Option<FontFaceId>,
}

impl FontCatalog {
    /// Loads the curated AureaOS font set once during service initialization.
    /// Optional faces are skipped when absent; the primary face is mandatory.
    /// Every file and the aggregate catalog are bounded before allocation.
    pub fn load_curated(root: &Path, generation: CatalogGeneration) -> FontServiceResult<Self> {
        const MAX_FACE_BYTES: u64 = 64 * 1024 * 1024;
        const MAX_CATALOG_BYTES: u64 = 192 * 1024 * 1024;
        let mut builder = FontCatalogBuilder::new(generation);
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
            builder.add_face(entry.face_info(), bytes, entry.primary)?;
        }
        builder.build()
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

    /// Returns every distinct installed family represented by this snapshot.
    ///
    /// The order is deterministic and follows the catalog's stable face IDs.
    /// Settings can present this complete list; specialized families such as
    /// symbols, mathematics and emoji are not silently hidden from users.
    pub fn families(&self) -> Vec<&str> {
        let mut families = self
            .faces
            .values()
            .map(|face| face.info().family.as_str())
            .collect::<Vec<_>>();
        families.sort_unstable_by(|left, right| {
            left.to_lowercase().cmp(&right.to_lowercase()).then_with(|| left.cmp(right))
        });
        families.dedup_by(|left, right| left.eq_ignore_ascii_case(right));
        families
    }

    /// Number of individual font faces in this immutable catalog snapshot.
    pub fn face_count(&self) -> usize {
        self.faces.len()
    }

    pub fn primary_face(&self) -> Option<FontFaceHandle> {
        self.primary.and_then(|id| self.face(id))
    }

    /// Deterministic family/weight matching. An omitted family means the
    /// primary face's family, never an arbitrary cross-family weight match.
    pub fn match_face(&self, request: &FontRequest) -> Option<FontFaceHandle> {
        let default_family = self.primary_face().map(|face| face.info().family.clone());
        let family = request.family.as_deref().or(default_family.as_deref());

        let candidates = self.faces.values().filter(|face| {
            family.is_none_or(|family| face.info().family.eq_ignore_ascii_case(family))
        });

        match request.weight {
            Some(weight) => candidates
                .min_by_key(|face| (face.info().weight.0.abs_diff(weight.0), face.info().id))
                .cloned(),
            None => candidates.min_by_key(|face| face.info().id).cloned(),
        }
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
        candidates.sort_by_key(|face| face.info().id);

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

/// Builder used during bounded service initialization, never in a frame path.
#[derive(Debug, Default)]
pub struct FontCatalogBuilder {
    generation: Option<CatalogGeneration>,
    faces: BTreeMap<FontFaceId, FontFaceHandle>,
    primary: Option<FontFaceId>,
}

impl FontCatalogBuilder {
    pub fn new(generation: CatalogGeneration) -> Self {
        Self {
            generation: Some(generation),
            ..Self::default()
        }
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
        if bytes.is_empty() {
            return Err(FontServiceError::EmptyFontData);
        }
        if primary && self.primary.is_some() {
            return Err(FontServiceError::MultiplePrimaryFaces);
        }
        if self.faces.contains_key(&info.id) {
            return Err(FontServiceError::DuplicateFaceId);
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
