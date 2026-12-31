// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::OfficeError;
use crate::xml::{Token, XmlReader};

/// The shared string table: every text cell points into it.
pub(super) fn read(part: &[u8]) -> Result<Vec<String>, OfficeError> {
    let mut reader = XmlReader::new(part)?;
    let mut strings = Vec::new();
    let mut current = String::new();
    let mut in_item = false;
    let mut in_text = false;
    let mut in_phonetic = false;
    while let Some(token) = reader.next_token()? {
        match token {
            Token::Start { name, .. } => match name.as_str() {
                "si" => {
                    in_item = true;
                    current.clear();
                }
                "rPh" => in_phonetic = true,
                "t" if in_item && !in_phonetic => in_text = true,
                _ => {}
            },
            Token::End { name } => match name.as_str() {
                "si" => {
                    in_item = false;
                    strings.push(std::mem::take(&mut current));
                }
                "rPh" => in_phonetic = false,
                "t" => in_text = false,
                _ => {}
            },
            Token::Text(text) if in_text => current.push_str(&text),
            Token::Text(_) => {}
        }
    }
    Ok(strings)
}
