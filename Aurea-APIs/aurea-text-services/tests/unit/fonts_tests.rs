// SPDX-License-Identifier: GPL-3.0-or-later
// AureaOS — Shared Text Services

use std::sync::Arc;

use aurea_desktop_api::fonts::{
    FontCatalogError, FontCatalogGeneration, FontCatalogProvider,
};
use aurea_font_services::{
    CatalogGeneration, FontCatalogBuilder, FontEmojiSupport, FontFaceId, FontFaceInfo,
    FontFaceStyle, FontWeight,
};

use crate::FontServices;

fn services(face_count: u64) -> FontServices {
    let mut builder = FontCatalogBuilder::new(CatalogGeneration(4));
    for index in 1..=face_count {
        let info = FontFaceInfo {
            id: FontFaceId(index),
            family: format!("Aurea Test Family {index:03}"),
            style_name: "Regular".to_owned(),
            style: FontFaceStyle::Normal,
            weight: FontWeight(400),
            emoji_support: FontEmojiSupport::Unspecified,
            source_id: format!("aurea-test-{index:03}"),
            upstream_url: None,
            license_id: None,
            license_path: None,
            variation_axes: Vec::new(),
            face_index: 0,
        };
        builder
            .add_face(info, Arc::from([0x00_u8, 0x01]), index == 1)
            .unwrap();
    }
    FontServices::from_catalog(builder.build().unwrap())
}

#[test]
fn catalog_pages_are_bounded_and_cover_inventory_without_duplicates() {
    let services = services(130);

    let first = services.list_faces(None, None, 64).unwrap();
    assert_eq!(first.generation, FontCatalogGeneration(4));
    assert_eq!(first.faces.len(), 64);
    assert!(!first.done);
    assert_eq!(first.next_cursor.as_deref(), Some("4:64"));

    let second = services
        .list_faces(Some(first.generation), first.next_cursor.as_deref(), 64)
        .unwrap();
    assert_eq!(second.faces.len(), 64);
    assert!(!second.done);
    assert_eq!(second.next_cursor.as_deref(), Some("4:128"));

    let third = services
        .list_faces(Some(second.generation), second.next_cursor.as_deref(), 64)
        .unwrap();
    assert_eq!(third.faces.len(), 2);
    assert!(third.done);
    assert!(third.next_cursor.is_none());

    let ids = first
        .faces
        .iter()
        .chain(&second.faces)
        .chain(&third.faces)
        .map(|face| face.id)
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(ids.len(), 130);
}

#[test]
fn catalog_rejects_invalid_page_sizes_and_cursor_offsets() {
    let services = services(3);

    assert_eq!(
        services.list_faces(None, None, 0).unwrap_err(),
        FontCatalogError::InvalidRequest
    );
    assert_eq!(
        services.list_faces(None, None, 65).unwrap_err(),
        FontCatalogError::InvalidRequest
    );
    assert_eq!(
        services.list_faces(None, Some("4:3"), 2).unwrap_err(),
        FontCatalogError::InvalidRequest
    );
    assert_eq!(
        services.list_faces(None, Some("4:99"), 2).unwrap_err(),
        FontCatalogError::InvalidRequest
    );
    assert_eq!(
        services.list_faces(None, Some("4:not-a-number"), 2).unwrap_err(),
        FontCatalogError::InvalidRequest
    );
    assert_eq!(
        services.list_faces(None, Some("4:+1"), 2).unwrap_err(),
        FontCatalogError::InvalidRequest
    );
}

#[test]
fn catalog_rejects_cursors_from_an_older_generation() {
    let services = services(3);

    assert_eq!(
        services.list_faces(None, Some("3:1"), 2).unwrap_err(),
        FontCatalogError::StaleGeneration
    );
    assert_eq!(
        services
            .list_faces(Some(FontCatalogGeneration(3)), None, 2)
            .unwrap_err(),
        FontCatalogError::StaleGeneration
    );
}

#[test]
fn opened_face_data_matches_the_requested_catalog_generation() {
    let services = services(2);
    let page = services.list_faces(None, None, 2).unwrap();
    let face = services
        .open_face(page.generation, page.faces[0].id)
        .unwrap();

    assert_eq!(face.generation, page.generation);
    assert_eq!(face.face_id, page.faces[0].id);
    assert_eq!(face.face_index, 0);
    assert_eq!(&*face.bytes, &[0x00, 0x01]);
}
