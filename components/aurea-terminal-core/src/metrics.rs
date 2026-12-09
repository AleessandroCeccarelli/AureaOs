// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Core
// Copyright (C) 2026 Alessandro Ceccarelli

//! Convert rendered pixel geometry into validated PTY character dimensions.

use crate::TerminalSize;

/// Physical pixel dimensions of the terminal content surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelSize {
    width: u32,
    height: u32,
}

impl PixelSize {
    pub const fn new(width: u32, height: u32) -> Option<Self> {
        if width == 0 || height == 0 { None } else { Some(Self { width, height }) }
    }

    pub const fn width(self) -> u32 { self.width }
    pub const fn height(self) -> u32 { self.height }
}

/// Physical pixel dimensions of one terminal cell.
///
/// Values include the full advance width and line height used by the renderer,
/// not glyph ink bounds. Callers must provide dimensions in the same physical
/// pixel coordinate space as PixelSize.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellMetrics {
    width: u16,
    height: u16,
}

impl CellMetrics {
    pub const fn new(width: u16, height: u16) -> Option<Self> {
        if width == 0 || height == 0 { None } else { Some(Self { width, height }) }
    }

    pub const fn width(self) -> u16 { self.width }
    pub const fn height(self) -> u16 { self.height }
}

/// Failure while deriving a PTY grid from rendered geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeometryError {
    EmptyPixelSize,
    EmptyCellMetrics,
    PixelDimensionTooLarge,
    GridDimensionTooLarge,
}

impl std::fmt::Display for GeometryError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyPixelSize => formatter.write_str("terminal surface pixel dimensions must be non-zero"),
            Self::EmptyCellMetrics => formatter.write_str("terminal cell metrics must be non-zero"),
            Self::PixelDimensionTooLarge => formatter.write_str("terminal pixel dimensions exceed PTY limits"),
            Self::GridDimensionTooLarge => formatter.write_str("terminal character grid exceeds PTY limits"),
        }
    }
}

impl std::error::Error for GeometryError {}

/// Immutable geometry snapshot shared by the renderer, screen and PTY adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalGeometry {
    pixels: PixelSize,
    cells: CellMetrics,
    size: TerminalSize,
}

impl TerminalGeometry {
    /// Derive whole terminal cells using floor division.
    ///
    /// Partial cells at the right and bottom edges remain unused. This avoids
    /// reporting a PTY grid larger than the drawable surface. Pixel values are
    /// the physical buffer dimensions after output scaling has been applied.
    pub fn from_pixels(
        pixels: PixelSize,
        cells: CellMetrics,
    ) -> Result<Self, GeometryError> {
        if pixels.width == 0 || pixels.height == 0 {
            return Err(GeometryError::EmptyPixelSize);
        }
        if cells.width == 0 || cells.height == 0 {
            return Err(GeometryError::EmptyCellMetrics);
        }
        let pixel_width = u16::try_from(pixels.width)
            .map_err(|_| GeometryError::PixelDimensionTooLarge)?;
        let pixel_height = u16::try_from(pixels.height)
            .map_err(|_| GeometryError::PixelDimensionTooLarge)?;
        let columns = pixels.width / u32::from(cells.width);
        let rows = pixels.height / u32::from(cells.height);
        let columns = u16::try_from(columns)
            .map_err(|_| GeometryError::GridDimensionTooLarge)?;
        let rows = u16::try_from(rows)
            .map_err(|_| GeometryError::GridDimensionTooLarge)?;
        let size = TerminalSize::new(rows, columns, pixel_width, pixel_height)
            .ok_or(GeometryError::EmptyPixelSize)?;
        Ok(Self { pixels, cells, size })
    }

    pub const fn pixels(self) -> PixelSize { self.pixels }
    pub const fn cell_metrics(self) -> CellMetrics { self.cells }
    pub const fn terminal_size(self) -> TerminalSize { self.size }

    /// Physical pixel remainder not occupied by complete character cells.
    pub const fn unused_right_pixels(self) -> u32 {
        self.pixels.width % self.cells.width as u32
    }

    pub const fn unused_bottom_pixels(self) -> u32 {
        self.pixels.height % self.cells.height as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_grid_from_physical_pixels_and_cell_advance() {
        let geometry = TerminalGeometry::from_pixels(
            PixelSize::new(3840, 2160).unwrap(),
            CellMetrics::new(16, 32).unwrap(),
        ).unwrap();
        let size = geometry.terminal_size();
        assert_eq!((size.columns(), size.rows()), (240, 67));
        assert_eq!((size.pixel_width(), size.pixel_height()), (3840, 2160));
        assert_eq!(geometry.unused_bottom_pixels(), 16);
    }

    #[test]
    fn preserves_fractional_cell_remainders_without_overstating_grid() {
        let geometry = TerminalGeometry::from_pixels(
            PixelSize::new(1001, 701).unwrap(),
            CellMetrics::new(9, 17).unwrap(),
        ).unwrap();
        let size = geometry.terminal_size();
        assert_eq!((size.columns(), size.rows()), (111, 41));
        assert_eq!(geometry.unused_right_pixels(), 2);
        assert_eq!(geometry.unused_bottom_pixels(), 4);
    }

    #[test]
    fn rejects_empty_geometry() {
        assert_eq!(
            TerminalGeometry::from_pixels(
                PixelSize::new(0, 600).unwrap_or(PixelSize { width: 0, height: 600 }),
                CellMetrics::new(8, 16).unwrap(),
            ).unwrap_err(),
            GeometryError::EmptyPixelSize,
        );
        assert!(PixelSize::new(0, 600).is_none());
        assert!(CellMetrics::new(8, 0).is_none());
    }

    #[test]
    fn rejects_dimensions_that_do_not_fit_pty_winsize() {
        assert_eq!(
            TerminalGeometry::from_pixels(
                PixelSize::new(70_000, 700).unwrap(),
                CellMetrics::new(8, 16).unwrap(),
            ).unwrap_err(),
            GeometryError::PixelDimensionTooLarge,
        );
    }

    #[test]
    fn rejects_surfaces_smaller_than_one_cell() {
        assert_eq!(
            TerminalGeometry::from_pixels(
                PixelSize::new(7, 15).unwrap(),
                CellMetrics::new(8, 16).unwrap(),
            ).unwrap_err(),
            GeometryError::EmptyPixelSize,
        );
    }
}
