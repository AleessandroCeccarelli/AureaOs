// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::Rotation;
use lopdf::Object;

use crate::arrange::check_unique;
use crate::{PageEditor, PagesError};

impl PageEditor {
    /// Turns the named pages by `by`, on top of the rotation they already have.
    pub fn rotate(&mut self, pages: &[usize], by: Rotation) -> Result<(), PagesError> {
        let ids = self.page_ids();
        check_unique(pages, ids.len())?;
        self.make_pages_self_contained();
        for &page in pages {
            let id = ids[page];
            let current = self
                .dictionary(id)
                .and_then(|dictionary| dictionary.get(b"Rotate").ok())
                .and_then(|value| value.as_i64().ok())
                .unwrap_or(0);
            let total = (current.rem_euclid(360) + i64::from(by.degrees())) % 360;
            if let Ok(Object::Dictionary(dictionary)) = self.document.get_object_mut(id) {
                dictionary.set("Rotate", Object::Integer(total));
            }
        }
        Ok(())
    }

    /// The rotation a page is shown with.
    pub fn rotation_of(&self, page: usize) -> Result<Rotation, PagesError> {
        let ids = self.page_ids();
        let id = *ids.get(page).ok_or(PagesError::PageOutOfRange {
            page,
            count: ids.len(),
        })?;
        let mut current = self.dictionary(id);
        for _ in 0..64 {
            let Some(dictionary) = current else { break };
            if let Ok(value) = dictionary.get(b"Rotate").and_then(Object::as_i64) {
                return Ok(match value.rem_euclid(360) {
                    90 => Rotation::Quarter,
                    180 => Rotation::Half,
                    270 => Rotation::ThreeQuarters,
                    _ => Rotation::None,
                });
            }
            current = dictionary
                .get(b"Parent")
                .and_then(Object::as_reference)
                .ok()
                .and_then(|parent| self.dictionary(parent));
        }
        Ok(Rotation::None)
    }
}
