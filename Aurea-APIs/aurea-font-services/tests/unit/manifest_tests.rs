// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-APIs/aurea-font-services/src/manifest.rs.
use super::*;
use std::collections::BTreeSet;

#[test]
fn manifest_has_unique_ids_and_paths() {
    let ids = AUREA_FONT_MANIFEST
        .iter()
        .map(|entry| entry.id)
        .collect::<BTreeSet<_>>();
    let paths = AUREA_FONT_MANIFEST
        .iter()
        .map(|entry| entry.relative_path)
        .collect::<BTreeSet<_>>();
    assert_eq!(ids.len(), AUREA_FONT_MANIFEST.len());
    assert_eq!(paths.len(), AUREA_FONT_MANIFEST.len());
    assert!(
        AUREA_FONT_MANIFEST
            .iter()
            .all(|entry| entry.face_index == 0)
    );
    assert!(
        AUREA_FONT_MANIFEST
            .iter()
            .all(|entry| entry.face_info().face_index == entry.face_index)
    );
    assert!(AUREA_FONT_MANIFEST.iter().all(|entry| {
        entry.upstream_url.starts_with("https://")
            && entry.license_id == "OFL-1.1"
            && !entry.license_path.trim().is_empty()
    }));
}

#[test]
fn manifest_has_exactly_one_primary_face() {
    assert_eq!(
        AUREA_FONT_MANIFEST
            .iter()
            .filter(|entry| entry.primary)
            .count(),
        1
    );
    assert_eq!(AUREA_FONT_MANIFEST[0].family, "Noto Sans");
}
