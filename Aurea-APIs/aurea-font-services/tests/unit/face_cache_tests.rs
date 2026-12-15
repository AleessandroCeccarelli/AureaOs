// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-font-services/src/face_cache.rs.
use super::*;
    use crate::{
        FontCatalogBuilder,
        face::{FontFaceInfo, FontFaceStyle, FontWeight},
    };
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct CountingParser {
        calls: Arc<AtomicUsize>,
        retained_bytes: usize,
    }

    impl FontFaceParser for CountingParser {
        type Parsed = usize;

        fn parse(&self, _face: &FontFaceHandle) -> FontServiceResult<Self::Parsed> {
            Ok(self.calls.fetch_add(1, Ordering::SeqCst) + 1)
        }

        fn retained_bytes(&self, _parsed: &Self::Parsed) -> usize {
            self.retained_bytes
        }
    }

    fn parser(calls: Arc<AtomicUsize>, retained_bytes: usize) -> CountingParser {
        CountingParser {
            calls,
            retained_bytes,
        }
    }

    fn catalog(id: u64, generation: u64) -> FontCatalog {
        let mut builder = FontCatalogBuilder::new(CatalogGeneration(generation));
        builder
            .add_face(
                FontFaceInfo {
                    id: FontFaceId(id),
                    family: "Aurea Test".to_owned(),
                    style_name: "Regular".to_owned(),
                    style: FontFaceStyle::Normal,
                    weight: FontWeight(400),
                    source_id: format!("test-{id}"),
                    face_index: 0,
                },
                Arc::<[u8]>::from([1_u8, 2, 3]),
                true,
            )
            .expect("test face should be valid");
        builder.build().expect("test catalog should be valid")
    }

    #[test]
    fn parsed_face_is_reused_within_one_generation() {
        let calls = Arc::new(AtomicUsize::new(0));
        let cache = ParsedFaceCache::new(parser(calls.clone(), 16), 4, 64)
            .expect("cache limits should be valid");
        let catalog = catalog(1, 1);

        let first = cache
            .get_or_parse(&catalog, FontFaceId(1))
            .expect("first parse should succeed");
        let second = cache
            .get_or_parse(&catalog, FontFaceId(1))
            .expect("cached lookup should succeed");

        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(cache.len().expect("cache lock should be healthy"), 1);
        assert_eq!(
            cache
                .retained_bytes()
                .expect("cache lock should be healthy"),
            16
        );
    }

    #[test]
    fn new_generation_does_not_reuse_stale_parsed_face() {
        let calls = Arc::new(AtomicUsize::new(0));
        let cache = ParsedFaceCache::new(parser(calls.clone(), 16), 4, 64)
            .expect("cache limits should be valid");

        let first = cache
            .get_or_parse(&catalog(1, 1), FontFaceId(1))
            .expect("first generation should parse");
        let second = cache
            .get_or_parse(&catalog(1, 2), FontFaceId(1))
            .expect("second generation should parse");

        assert!(!Arc::ptr_eq(&first, &second));
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn cache_enforces_entry_budget() {
        let calls = Arc::new(AtomicUsize::new(0));
        let cache =
            ParsedFaceCache::new(parser(calls, 16), 1, 64).expect("cache limits should be valid");

        cache
            .get_or_parse(&catalog(1, 1), FontFaceId(1))
            .expect("first face should fit");

        assert!(matches!(
            cache.get_or_parse(&catalog(2, 1), FontFaceId(2)),
            Err(FontServiceError::ResourceLimit)
        ));
        assert_eq!(cache.len().expect("cache lock should be healthy"), 1);
    }

    #[test]
    fn cache_enforces_retained_memory_budget() {
        let calls = Arc::new(AtomicUsize::new(0));
        let cache = ParsedFaceCache::new(parser(calls.clone(), 48), 4, 32)
            .expect("cache limits should be valid");

        assert!(matches!(
            cache.get_or_parse(&catalog(1, 1), FontFaceId(1)),
            Err(FontServiceError::ResourceLimit)
        ));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(cache.len().expect("cache lock should be healthy"), 0);
        assert_eq!(
            cache
                .retained_bytes()
                .expect("cache lock should be healthy"),
            0
        );
    }

    #[test]
    fn missing_face_is_reported_without_parsing() {
        let calls = Arc::new(AtomicUsize::new(0));
        let cache = ParsedFaceCache::new(parser(calls.clone(), 16), 4, 64)
            .expect("cache limits should be valid");

        assert!(matches!(
            cache.get_or_parse(&catalog(1, 1), FontFaceId(2)),
            Err(FontServiceError::FaceUnavailable)
        ));
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn retaining_generation_keeps_active_arcs_valid_and_releases_budget() {
        let calls = Arc::new(AtomicUsize::new(0));
        let cache =
            ParsedFaceCache::new(parser(calls, 16), 4, 64).expect("cache limits should be valid");
        let active = cache
            .get_or_parse(&catalog(1, 1), FontFaceId(1))
            .expect("face should parse");

        assert_eq!(
            cache
                .retain_generation(CatalogGeneration(2))
                .expect("cache lock should be healthy"),
            1
        );
        assert_eq!(cache.len().expect("cache lock should be healthy"), 0);
        assert_eq!(
            cache
                .retained_bytes()
                .expect("cache lock should be healthy"),
            0
        );
        assert_eq!(*active, 1);
    }

    struct ParsedCoverageFace;

    impl ParsedFontFace for ParsedCoverageFace {
        fn shape_cluster_coverage(&self, grapheme: &str) -> FontServiceResult<CoverageStatus> {
            Ok(match grapheme {
                "👩‍💻" => CoverageStatus::Covered,
                "A" => CoverageStatus::Unverified,
                _ => CoverageStatus::Missing,
            })
        }
    }

    struct CoverageCountingParser(Arc<AtomicUsize>);

    impl FontFaceParser for CoverageCountingParser {
        type Parsed = ParsedCoverageFace;

        fn parse(&self, _face: &FontFaceHandle) -> FontServiceResult<Self::Parsed> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(ParsedCoverageFace)
        }

        fn retained_bytes(&self, _parsed: &Self::Parsed) -> usize {
            8
        }
    }

    #[test]
    fn cached_coverage_reuses_parsed_face_and_preserves_complete_grapheme() {
        let calls = Arc::new(AtomicUsize::new(0));
        let coverage = CachedFontCoverage::new(CoverageCountingParser(calls.clone()), 4, 64)
            .expect("cache limits should be valid");
        let catalog = catalog(1, 42);

        let first = coverage
            .coverage(&catalog, FontFaceId(1), "👩‍💻")
            .expect("first coverage check should succeed");
        let second = coverage
            .coverage(&catalog, FontFaceId(1), "👩‍💻")
            .expect("cached coverage check should succeed");

        assert_eq!(first, CoverageStatus::Covered);
        assert_eq!(second, CoverageStatus::Covered);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            coverage
                .cached_faces()
                .expect("cache lock should be healthy"),
            1
        );
        assert_eq!(
            coverage
                .retained_bytes()
                .expect("cache lock should be healthy"),
            8
        );
    }

    #[test]
    fn cached_coverage_preserves_unverified_backend_result() {
        let calls = Arc::new(AtomicUsize::new(0));
        let coverage = CachedFontCoverage::new(CoverageCountingParser(calls), 4, 64)
            .expect("cache limits should be valid");
        let catalog = catalog(1, 43);

        let result = coverage
            .coverage(&catalog, FontFaceId(1), "A")
            .expect("coverage query should succeed");

        assert_eq!(result, CoverageStatus::Unverified);
    }

    struct FailingCoverageFace;

    impl ParsedFontFace for FailingCoverageFace {
        fn shape_cluster_coverage(&self, _grapheme: &str) -> FontServiceResult<CoverageStatus> {
            Err(FontServiceError::MissingGlyphCoverage)
        }
    }

    struct FailingCoverageParser;

    impl FontFaceParser for FailingCoverageParser {
        type Parsed = FailingCoverageFace;

        fn parse(&self, _face: &FontFaceHandle) -> FontServiceResult<Self::Parsed> {
            Ok(FailingCoverageFace)
        }

        fn retained_bytes(&self, _parsed: &Self::Parsed) -> usize {
            1
        }
    }

    #[test]
    fn cached_coverage_propagates_backend_errors() {
        let coverage = CachedFontCoverage::new(FailingCoverageParser, 4, 64)
            .expect("cache limits should be valid");
        let catalog = catalog(1, 44);

        assert_eq!(
            coverage
                .coverage(&catalog, FontFaceId(1), "👩‍💻")
                .unwrap_err(),
            FontServiceError::MissingGlyphCoverage,
        );
    }

    #[test]
    fn zero_capacity_is_rejected() {
        let calls = Arc::new(AtomicUsize::new(0));
        assert!(matches!(
            ParsedFaceCache::new(parser(calls, 16), 0, 64),
            Err(FontServiceError::ResourceLimit)
        ));
        let calls = Arc::new(AtomicUsize::new(0));
        assert!(matches!(
            ParsedFaceCache::new(parser(calls, 16), 4, 0),
            Err(FontServiceError::ResourceLimit)
        ));
    }
