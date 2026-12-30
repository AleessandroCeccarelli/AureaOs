// SPDX-License-Identifier: GPL-3.0-or-later
// AureaOS — Shared Font Services

use std::sync::Arc;

use aurea_font_services::{
    CatalogGeneration, FontCatalogBuilder, FontCatalogStore, FontFaceId, FontFaceInfo,
    FontFaceStyle, FontServiceError, FontWeight,
};

fn catalog(generation: u64) -> aurea_font_services::FontCatalog {
    let info = FontFaceInfo {
        id: FontFaceId(1),
        family: "Aurea Test Sans".to_owned(),
        style_name: "Regular".to_owned(),
        style: FontFaceStyle::Normal,
        weight: FontWeight(400),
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

    assert_eq!(
        store.publish(catalog(2)).unwrap(),
        CatalogGeneration(2)
    );
    assert_eq!(store.snapshot().unwrap().generation(), CatalogGeneration(2));

    // Consumers holding an earlier snapshot are not invalidated or mutated.
    assert_eq!(old_snapshot.generation(), CatalogGeneration(1));
}
