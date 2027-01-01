// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_desktop_api::fonts::{FontCatalogProvider, FontCatalogGeneration, FontFaceId, FontStyle};
use aurea_font_client::FontCatalogClient;

use crate::{TextError, TextFace};

impl TextFace {
    /// Opens a face through the session-owned AureaOS font catalog.
    ///
    /// No application-side font directory scan, Fontconfig query or
    /// distribution font fallback is performed.
    pub fn system(size: f32, family: Option<&str>) -> Result<Self, TextError> {
        let client = FontCatalogClient::session().map_err(|_| TextError::NoSystemFont)?;
        let (generation, primary) = client
            .primary_face()
            .map_err(|_| TextError::NoSystemFont)?;
        let face_id = match family {
            None => primary,
            Some(name) => find_family(&client, generation, name)?,
        };
        let data = client
            .open_face(generation, face_id)
            .map_err(|_| TextError::NoSystemFont)?;
        if data.generation != generation || data.face_id != face_id {
            return Err(TextError::NoSystemFont);
        }
        Self::from_bytes(data.bytes.to_vec(), data.face_index, size)
    }
}

fn find_family(
    provider: &dyn FontCatalogProvider,
    generation: FontCatalogGeneration,
    family: &str,
) -> Result<FontFaceId, TextError> {
    let mut cursor = None;
    let mut selected: Option<(u16, FontFaceId)> = None;
    for _ in 0..8 {
        let page = provider
            .list_faces(Some(generation), cursor.as_deref(), 64)
            .map_err(|_| TextError::NoSystemFont)?;
        if page.generation != generation || page.faces.len() > 64 {
            return Err(TextError::NoSystemFont);
        }
        for face in page.faces {
            if face.family.eq_ignore_ascii_case(family) && face.style == FontStyle::Normal {
                let score = face.weight.abs_diff(400);
                if selected.is_none_or(|(best, _)| score < best) {
                    selected = Some((score, face.id));
                }
            }
        }
        if page.done {
            return selected.map(|(_, id)| id).ok_or(TextError::NoSystemFont);
        }
        cursor = page.next_cursor;
        if cursor.as_deref().is_none_or(str::is_empty) {
            return Err(TextError::NoSystemFont);
        }
    }
    Err(TextError::NoSystemFont)
}
