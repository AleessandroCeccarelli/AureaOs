// SPDX-License-Identifier: GPL-3.0-or-later
// AureaOS — Aurea Shell

use std::time::Duration;

use aurea_desktop_api::fonts::{FontCatalogGeneration, FontFaceId};
use aurea_font_services::{
    CatalogGeneration, FontCatalogBuilder, FontEmojiSupport, FontFaceId as CatalogFaceId,
    FontFaceInfo, FontFaceStyle, FontWeight,
};
use aurea_text_services::FontServices;

use crate::runtime::font_catalog::FontDescriptorPreparer;

fn services() -> FontServices {
    let mut builder = FontCatalogBuilder::new(CatalogGeneration(4));
    builder
        .add_face(
            FontFaceInfo {
                id: CatalogFaceId(11),
                family: "Aurea Test".to_owned(),
                style_name: "Regular".to_owned(),
                style: FontFaceStyle::Normal,
                weight: FontWeight(400),
                emoji_support: FontEmojiSupport::Unspecified,
                source_id: "aurea-test-face".to_owned(),
                upstream_url: None,
                license_id: None,
                license_path: None,
                variation_axes: Vec::new(),
                face_index: 3,
            },
            std::sync::Arc::from([0x00_u8, 0x01, 0x02, 0x03]),
            true,
        )
        .unwrap();
    FontServices::from_catalog(builder.build().unwrap())
}

#[test]
fn worker_prepares_and_caches_a_sealed_face_descriptor() {
    let preparer = FontDescriptorPreparer::start(services()).unwrap();
    preparer.retain_generation(FontCatalogGeneration(4));

    let completion = preparer
        .request(FontCatalogGeneration(4), FontFaceId(11))
        .unwrap();
    assert_eq!(
        completion.recv_timeout(Duration::from_secs(2)).unwrap(),
        Ok(())
    );

    let (descriptor, metadata) = preparer
        .prepared(FontCatalogGeneration(4), FontFaceId(11))
        .unwrap()
        .unwrap();
    assert_eq!(metadata.byte_length, 4);
    assert_eq!(metadata.face_index, 3);
    drop(descriptor);
}

#[test]
fn worker_rejects_requests_for_a_stale_catalog_generation() {
    let preparer = FontDescriptorPreparer::start(services()).unwrap();
    preparer.retain_generation(FontCatalogGeneration(5));

    let completion = preparer
        .request(FontCatalogGeneration(4), FontFaceId(11))
        .unwrap();
    assert_eq!(
        completion.recv_timeout(Duration::from_secs(2)).unwrap(),
        Err(crate::runtime::font_catalog::memfd::FontPreparationError::StaleGeneration)
    );
    assert!(
        preparer
            .prepared(FontCatalogGeneration(4), FontFaceId(11))
            .unwrap()
            .is_none()
    );
}
