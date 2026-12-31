// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::collections::HashMap;

use super::number_format::{NumberFormat, builtin, from_code};
use crate::OfficeError;
use crate::xml::{Token, XmlReader};

/// The number format of each cell style (`s` attribute of a cell).
#[derive(Debug, Default)]
pub(super) struct CellStyles {
    formats: Vec<NumberFormat>,
}

impl CellStyles {
    pub(super) fn format(&self, style: Option<usize>) -> NumberFormat {
        style
            .and_then(|index| self.formats.get(index))
            .copied()
            .unwrap_or_default()
    }
}

pub(super) fn read(part: &[u8]) -> Result<CellStyles, OfficeError> {
    let mut reader = XmlReader::new(part)?;
    let mut custom: HashMap<u32, NumberFormat> = HashMap::new();
    let mut in_cell_xfs = false;
    let mut formats = Vec::new();
    while let Some(token) = reader.next_token()? {
        match &token {
            Token::Start { name, .. } if name == "numFmt" => {
                if let (Some(id), Some(code)) = (
                    token.attr("numFmtId").and_then(|id| id.parse().ok()),
                    token.attr("formatCode"),
                ) {
                    custom.insert(id, from_code(code));
                }
            }
            Token::Start { name, .. } if name == "cellXfs" => in_cell_xfs = true,
            Token::End { name } if name == "cellXfs" => in_cell_xfs = false,
            Token::Start { name, .. } if name == "xf" && in_cell_xfs => {
                let id: u32 = token
                    .attr("numFmtId")
                    .and_then(|id| id.parse().ok())
                    .unwrap_or(0);
                formats.push(custom.get(&id).copied().unwrap_or_else(|| builtin(id)));
            }
            _ => {}
        }
    }
    Ok(CellStyles { formats })
}
