// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Select Graphic Rendition (`CSI Pm m`).

use super::TerminalScreen;
use crate::{CellAttributes, TerminalColor, UnderlineStyle};

impl TerminalScreen {
    pub(super) fn sgr(&mut self, values: &[u16]) {
        if values.is_empty() {
            self.grid.attributes = CellAttributes::default();
            return;
        }
        let mut index = 0;
        while index < values.len() {
            let attributes = &mut self.grid.attributes;
            match values[index] {
                0 => *attributes = CellAttributes::default(),
                1 => attributes.bold = true,
                2 => attributes.faint = true,
                3 => attributes.italic = true,
                4 => attributes.underline = UnderlineStyle::Single,
                7 => attributes.inverse = true,
                8 => attributes.hidden = true,
                9 => attributes.strike = true,
                21 => attributes.underline = UnderlineStyle::Double,
                22 => {
                    attributes.bold = false;
                    attributes.faint = false;
                }
                23 => attributes.italic = false,
                24 => attributes.underline = UnderlineStyle::None,
                27 => attributes.inverse = false,
                28 => attributes.hidden = false,
                29 => attributes.strike = false,
                30..=37 => {
                    attributes.foreground = TerminalColor::Indexed((values[index] - 30) as u8)
                }
                39 => attributes.foreground = TerminalColor::Default,
                40..=47 => {
                    attributes.background = TerminalColor::Indexed((values[index] - 40) as u8)
                }
                49 => attributes.background = TerminalColor::Default,
                90..=97 => {
                    attributes.foreground = TerminalColor::Indexed((values[index] - 90 + 8) as u8)
                }
                100..=107 => {
                    attributes.background = TerminalColor::Indexed((values[index] - 100 + 8) as u8)
                }
                38 | 48 if values.get(index + 1) == Some(&5) && values.len() > index + 2 => {
                    let color = TerminalColor::Indexed(values[index + 2].min(255) as u8);
                    if values[index] == 38 {
                        attributes.foreground = color;
                    } else {
                        attributes.background = color;
                    }
                    index += 2;
                }
                38 | 48 if values.get(index + 1) == Some(&2) && values.len() > index + 4 => {
                    let color = TerminalColor::Rgb {
                        red: values[index + 2].min(255) as u8,
                        green: values[index + 3].min(255) as u8,
                        blue: values[index + 4].min(255) as u8,
                    };
                    if values[index] == 38 {
                        attributes.foreground = color;
                    } else {
                        attributes.background = color;
                    }
                    index += 4;
                }
                _ => {}
            }
            index += 1;
        }
    }
}
