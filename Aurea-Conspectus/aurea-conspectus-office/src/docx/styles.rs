// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::collections::HashMap;

use crate::OfficeError;
use crate::word::ParagraphKind;
use crate::xml::{Token, XmlReader};

/// What each paragraph style means, by style id.
#[derive(Debug, Default)]
pub(super) struct ParagraphStyles {
    kinds: HashMap<String, ParagraphKind>,
}

impl ParagraphStyles {
    pub(super) fn kind(&self, id: &str) -> ParagraphKind {
        self.kinds.get(id).copied().unwrap_or_default()
    }
}

/// Style ids can be translated ("Titolo1"), but Word keeps the built-in
/// style *names* in English ("heading 1"), so the name decides.
pub(super) fn read(part: &[u8]) -> Result<ParagraphStyles, OfficeError> {
    let mut reader = XmlReader::new(part)?;
    let mut kinds = HashMap::new();
    let mut current: Option<String> = None;
    while let Some(token) = reader.next_token()? {
        match &token {
            Token::Start { name, .. } if name == "style" => {
                current = (token.attr("type") == Some("paragraph"))
                    .then(|| token.attr("styleId").map(str::to_owned))
                    .flatten();
            }
            Token::End { name } if name == "style" => current = None,
            Token::Start { name, .. } if name == "name" => {
                if let (Some(id), Some(value)) = (&current, token.attr("val"))
                    && let Some(kind) = kind_of(&value.to_lowercase())
                {
                    kinds.insert(id.clone(), kind);
                }
            }
            _ => {}
        }
    }
    Ok(ParagraphStyles { kinds })
}

fn kind_of(name: &str) -> Option<ParagraphKind> {
    if name == "title" {
        return Some(ParagraphKind::Title);
    }
    if let Some(level) = name.strip_prefix("heading ") {
        let level: u8 = level.trim().parse().ok()?;
        return (1..=9)
            .contains(&level)
            .then_some(ParagraphKind::Heading(level));
    }
    if name.starts_with("list bullet") {
        return Some(ParagraphKind::ListItem {
            level: 0,
            ordered: false,
        });
    }
    if name.starts_with("list number") {
        return Some(ParagraphKind::ListItem {
            level: 0,
            ordered: true,
        });
    }
    None
}
