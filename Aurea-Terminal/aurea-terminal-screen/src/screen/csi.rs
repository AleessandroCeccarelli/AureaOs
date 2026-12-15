// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! `CSI` sequence dispatch.

use super::TerminalScreen;

/// Largest repeat count accepted from one sequence.
const MAX_COUNT: usize = 1000;

impl TerminalScreen {
    pub(super) fn csi(&mut self, params: &[Vec<u16>], intermediates: &[u8], action: char) {
        let values: Vec<u16> = params
            .iter()
            .map(|group| group.first().copied().unwrap_or(0))
            .collect();
        match intermediates {
            [] => self.csi_standard(params, &values, action),
            [b'?'] => match action {
                'h' | 'l' => self.private_modes(&values, action == 'h'),
                _ => {}
            },
            [b'>'] if action == 'c' => self.report_device_attributes(true),
            [b' '] if action == 'q' => self
                .modes
                .set_cursor_style(values.first().copied().unwrap_or(0)),
            _ => {}
        }
    }

    fn csi_standard(&mut self, params: &[Vec<u16>], values: &[u16], action: char) {
        let first = values.first().copied().unwrap_or(0);
        let count = usize::from(first.max(1)).min(MAX_COUNT);
        match action {
            'A' => self.grid.move_relative(-(count as isize), 0),
            'B' | 'e' => self.grid.move_relative(count as isize, 0),
            'C' | 'a' => self.grid.move_relative(0, count as isize),
            'D' => self.grid.move_relative(0, -(count as isize)),
            'E' => {
                self.grid.move_relative(count as isize, 0);
                self.grid.carriage_return();
            }
            'F' => {
                self.grid.move_relative(-(count as isize), 0);
                self.grid.carriage_return();
            }
            'G' | '`' => self.grid.set_column(usize::from(first.max(1) - 1)),
            'd' => {
                let column = self.grid.cursor.column;
                self.grid.move_cursor(usize::from(first.max(1) - 1), column);
            }
            'H' | 'f' => {
                let row = usize::from(values.first().copied().unwrap_or(1).max(1) - 1);
                let column = usize::from(values.get(1).copied().unwrap_or(1).max(1) - 1);
                self.grid.move_cursor(row, column);
            }
            'I' => {
                let target = self.tab_stops.forward(self.grid.cursor.column, count);
                self.grid.set_column(target);
            }
            'Z' => {
                let target = self.tab_stops.backward(self.grid.cursor.column, count);
                self.grid.set_column(target);
            }
            'J' => self.grid.erase_display(first),
            'K' => self.grid.erase_line(first),
            'L' => self.grid.insert_lines(count),
            'M' => self.grid.delete_lines(count),
            '@' => self.grid.insert_chars(count),
            'P' => self.grid.delete_chars(count),
            'X' => self.grid.erase_chars(count),
            'S' => self.grid.scroll_up(count),
            'T' => self.grid.scroll_down(count),
            'g' => match first {
                0 => self.tab_stops.clear(self.grid.cursor.column),
                3 => self.tab_stops.clear_all(),
                _ => {}
            },
            'h' | 'l' => self.ansi_modes(values, action == 'h'),
            'm' => {
                let sgr_values: Vec<u16> = params
                    .iter()
                    .flat_map(|group| group.iter().copied())
                    .collect();
                self.sgr(&sgr_values);
            }
            'n' => self.report_status(first),
            'c' if first == 0 => self.report_device_attributes(false),
            't' if first == 18 => self.report_text_area_size(),
            'r' => {
                let top = usize::from(values.first().copied().unwrap_or(1).max(1) - 1);
                let bottom =
                    usize::from(values.get(1).copied().unwrap_or(self.rows() as u16).max(1) - 1);
                self.grid.set_scroll_region(top, bottom);
            }
            's' => self.grid.save_cursor(),
            'u' => self.grid.restore_cursor(),
            _ => {}
        }
    }
}
