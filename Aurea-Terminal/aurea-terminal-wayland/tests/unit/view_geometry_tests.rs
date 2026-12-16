use super::{geometry_for, points_to_pixels};
use crate::font_backend::CellMetrics;

fn cells() -> CellMetrics {
    CellMetrics {
        cell_width: 9,
        cell_height: 18,
        baseline: 14,
    }
}

#[test]
fn surface_pixels_become_a_whole_character_grid() {
    let geometry = geometry_for(960, 640, cells()).unwrap();
    let size = geometry.terminal_size();
    assert_eq!((size.columns(), size.rows()), (106, 35));
}

#[test]
fn a_surface_smaller_than_one_cell_is_rejected() {
    assert!(geometry_for(4, 4, cells()).is_err());
    assert!(geometry_for(0, 100, cells()).is_err());
}

#[test]
fn points_convert_at_96_dpi() {
    assert_eq!(points_to_pixels(12.0), 16.0);
}
