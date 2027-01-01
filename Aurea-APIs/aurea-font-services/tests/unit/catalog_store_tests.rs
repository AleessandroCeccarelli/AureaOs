// SPDX-License-Identifier: GPL-3.0-or-later
// AureaOS — Shared Font Services

use std::sync::Arc;

use crate::{
    CatalogGeneration, FontCatalogBuilder, FontCatalogStore, FontEmojiSupport, FontFaceId,
    FontFaceInfo, FontFaceStyle, FontServiceError, FontWeight,
};

fn catalog(generation: u64) -> crate::FontCatalog {
    let info = FontFaceInfo {
        id: FontFaceId(1),
        family: "Aurea Test Sans".to_owned(),
        style_name: "Regular".to_owned(),
        style: FontFaceStyle::Normal,
        weight: FontWeight(400),
        emoji_support: FontEmojiSupport::Unspecified,
        source_id: "aurea-test-primary".to_owned(),
        upstream_url: None,
        license_id: None,
        license_path: None,
        variation_axes: Vec::new(),
        face_index: 0,
    };
    let mut builder = FontCatalogBuilder::new(CatalogGeneration(generation));
    builder
        .add_face(info, Arc::from([0x00_u8, 0x01]), true)
        .unwrap();
    builder.build().unwrap()
}

#[test]
fn store_publishes_only_newer_complete_generations() {
    let store = FontCatalogStore::new(catalog(1));
    let old_snapshot = store.snapshot().unwrap();

    assert_eq!(
        store.publish(catalog(1)).unwrap_err(),
        FontServiceError::CatalogGenerationNotNewer
    );
    assert_eq!(
        store.publish(catalog(0)).unwrap_err(),
        FontServiceError::CatalogGenerationNotNewer
    );

    assert_eq!(store.publish(catalog(2)).unwrap(), CatalogGeneration(2));
    assert_eq!(store.snapshot().unwrap().generation(), CatalogGeneration(2));

    // Consumers holding an earlier snapshot are not invalidated or mutated.
    assert_eq!(old_snapshot.generation(), CatalogGeneration(1));
}

#[test]
fn refresh_builds_and_publishes_the_next_generation() {
    let store = FontCatalogStore::new(catalog(7));
    let old_snapshot = store.snapshot().unwrap();

    let published = store
        .refresh(|generation| {
            assert_eq!(generation, CatalogGeneration(8));
            Ok(catalog(generation.0))
        })
        .unwrap();

    assert_eq!(published, CatalogGeneration(8));
    assert_eq!(store.snapshot().unwrap().generation(), CatalogGeneration(8));
    assert_eq!(old_snapshot.generation(), CatalogGeneration(7));
}

#[test]
fn failed_refresh_keeps_the_current_snapshot() {
    let store = FontCatalogStore::new(catalog(3));

    assert_eq!(
        store
            .refresh(|_| Err(FontServiceError::FontSourceUnavailable))
            .unwrap_err(),
        FontServiceError::FontSourceUnavailable
    );
    assert_eq!(store.snapshot().unwrap().generation(), CatalogGeneration(3));
}

#[test]
fn refresh_rejects_a_builder_that_returns_the_wrong_generation() {
    let store = FontCatalogStore::new(catalog(4));

    assert_eq!(
        store.refresh(|_| Ok(catalog(99))).unwrap_err(),
        FontServiceError::CatalogGenerationNotNewer
    );
    assert_eq!(store.snapshot().unwrap().generation(), CatalogGeneration(4));
}
