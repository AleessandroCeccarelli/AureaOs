// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Switching between the primary and alternate screens.

use super::TerminalScreen;
use crate::Grid;

impl TerminalScreen {
    pub(super) fn switch_alternate(
        &mut self,
        enabled: bool,
        clear: bool,
        save_primary_cursor: bool,
    ) {
        if enabled == self.alternate_active {
            return;
        }
        if enabled {
            if save_primary_cursor {
                self.grid.save_cursor();
            }
            if self.inactive_grid.is_none() {
                let rows = self.grid.rows();
                let columns = self.grid.columns();
                self.inactive_grid = Grid::new(rows, columns, 0).ok();
            }
            if let Some(inactive) = &mut self.inactive_grid {
                if clear {
                    inactive.reset();
                }
                std::mem::swap(&mut self.grid, inactive);
                self.alternate_active = true;
            }
        } else if let Some(inactive) = &mut self.inactive_grid {
            std::mem::swap(&mut self.grid, inactive);
            self.alternate_active = false;
            if save_primary_cursor {
                self.grid.restore_cursor();
            }
            if clear {
                inactive.reset();
            }
        }
    }
}
