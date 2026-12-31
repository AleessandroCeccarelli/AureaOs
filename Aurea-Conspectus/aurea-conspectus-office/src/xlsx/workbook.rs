// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::collections::HashMap;

use crate::OfficeError;
use crate::package::Package;
use crate::xml::{Token, XmlReader};

pub(super) struct SheetEntry {
    pub name: String,
    pub part: String,
}

pub(super) struct WorkbookInfo {
    pub sheets: Vec<SheetEntry>,
    pub date1904: bool,
}

/// Finds the visible sheets and where their XML lives.
pub(super) fn read(package: &mut Package<'_>) -> Result<WorkbookInfo, OfficeError> {
    let workbook = package.require_part("xl/workbook.xml")?;
    let relationships = match package.read_part("xl/_rels/workbook.xml.rels")? {
        Some(part) => targets(&part)?,
        None => HashMap::new(),
    };
    let mut reader = XmlReader::new(&workbook)?;
    let mut sheets = Vec::new();
    let mut date1904 = false;
    while let Some(token) = reader.next_token()? {
        let Token::Start { name, .. } = &token else {
            continue;
        };
        match name.as_str() {
            "workbookPr" => {
                date1904 = matches!(token.attr("date1904"), Some("1" | "true"));
            }
            "sheet" => {
                if matches!(token.attr("state"), Some("hidden" | "veryHidden")) {
                    continue;
                }
                let name = token.attr("name").unwrap_or("").to_owned();
                let id = token.attr("id").ok_or(OfficeError::Corrupt)?;
                let target = relationships.get(id).ok_or(OfficeError::Corrupt)?;
                sheets.push(SheetEntry {
                    name,
                    part: target.clone(),
                });
            }
            _ => {}
        }
    }
    Ok(WorkbookInfo { sheets, date1904 })
}

/// Relationship id -> part name inside the package.
fn targets(part: &[u8]) -> Result<HashMap<String, String>, OfficeError> {
    let mut reader = XmlReader::new(part)?;
    let mut map = HashMap::new();
    while let Some(token) = reader.next_token()? {
        if let (Some(id), Some(target)) = (token.attr("Id"), token.attr("Target")) {
            let target = match target.strip_prefix('/') {
                Some(absolute) => absolute.to_owned(),
                None => format!("xl/{target}"),
            };
            map.insert(id.to_owned(), target);
        }
    }
    Ok(map)
}
