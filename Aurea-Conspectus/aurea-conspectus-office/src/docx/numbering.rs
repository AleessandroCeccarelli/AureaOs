// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::collections::HashMap;

use crate::OfficeError;
use crate::xml::{Token, XmlReader};

/// Whether each list level is numbered (true) or bulleted (false).
#[derive(Debug, Default)]
pub(super) struct Numbering {
    levels: HashMap<(String, u8), bool>,
}

impl Numbering {
    /// `None` when the list is unknown; the paragraph is then a bullet.
    pub(super) fn is_ordered(&self, num_id: &str, level: u8) -> Option<bool> {
        self.levels.get(&(num_id.to_owned(), level)).copied()
    }
}

pub(super) fn read(part: &[u8]) -> Result<Numbering, OfficeError> {
    let mut reader = XmlReader::new(part)?;
    let mut abstract_levels: HashMap<String, HashMap<u8, bool>> = HashMap::new();
    let mut nums: Vec<(String, String)> = Vec::new();
    let mut abstract_id: Option<String> = None;
    let mut level: Option<u8> = None;
    let mut num_id: Option<String> = None;
    while let Some(token) = reader.next_token()? {
        match &token {
            Token::Start { name, .. } => match name.as_str() {
                "abstractNum" => abstract_id = token.attr("abstractNumId").map(str::to_owned),
                "lvl" => level = token.attr("ilvl").and_then(|v| v.parse().ok()),
                "numFmt" => {
                    if let (Some(id), Some(level), Some(format)) =
                        (&abstract_id, level, token.attr("val"))
                    {
                        abstract_levels
                            .entry(id.clone())
                            .or_default()
                            .insert(level, !matches!(format, "bullet" | "none"));
                    }
                }
                "num" => num_id = token.attr("numId").map(str::to_owned),
                "abstractNumId" if num_id.is_some() => {
                    if let (Some(num), Some(target)) = (&num_id, token.attr("val")) {
                        nums.push((num.clone(), target.to_owned()));
                    }
                }
                _ => {}
            },
            Token::End { name } => match name.as_str() {
                "abstractNum" => abstract_id = None,
                "lvl" => level = None,
                "num" => num_id = None,
                _ => {}
            },
            Token::Text(_) => {}
        }
    }
    let mut levels = HashMap::new();
    for (num, target) in nums {
        if let Some(found) = abstract_levels.get(&target) {
            for (level, ordered) in found {
                levels.insert((num.clone(), *level), *ordered);
            }
        }
    }
    Ok(Numbering { levels })
}
