use super::cell_at;

#[test]
fn positions_map_to_cells() {
    let point = cell_at(25.0, 41.0, 10, 20, 80, 24);
    assert_eq!((point.row, point.column), (2, 2));
}

#[test]
fn positions_outside_the_grid_are_clamped() {
    let before = cell_at(-5.0, -1.0, 10, 20, 80, 24);
    assert_eq!((before.row, before.column), (0, 0));
    let after = cell_at(5000.0, 5000.0, 10, 20, 80, 24);
    assert_eq!((after.row, after.column), (23, 79));
    let invalid = cell_at(f64::NAN, f64::INFINITY, 10, 20, 80, 24);
    assert_eq!((invalid.row, invalid.column), (0, 0));
}

#[test]
fn degenerate_grids_do_not_panic() {
    let point = cell_at(10.0, 10.0, 0, 0, 0, 0);
    assert_eq!((point.row, point.column), (0, 0));
}
