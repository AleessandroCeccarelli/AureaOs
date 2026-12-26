use super::{ResizeEdge, edge_at};

const SIZE: (f64, f64) = (800.0, 600.0);

#[test]
fn the_interior_grabs_nothing() {
    assert_eq!(edge_at((400.0, 300.0), SIZE, 6.0), None);
    assert_eq!(edge_at((6.0, 300.0), SIZE, 6.0), None);
}

#[test]
fn sides_and_corners_are_found() {
    assert_eq!(edge_at((400.0, 2.0), SIZE, 6.0), Some(ResizeEdge::Top));
    assert_eq!(edge_at((400.0, 599.0), SIZE, 6.0), Some(ResizeEdge::Bottom));
    assert_eq!(edge_at((1.0, 300.0), SIZE, 6.0), Some(ResizeEdge::Left));
    assert_eq!(edge_at((799.0, 300.0), SIZE, 6.0), Some(ResizeEdge::Right));
    assert_eq!(edge_at((1.0, 1.0), SIZE, 6.0), Some(ResizeEdge::TopLeft));
    assert_eq!(edge_at((799.0, 1.0), SIZE, 6.0), Some(ResizeEdge::TopRight));
    assert_eq!(
        edge_at((1.0, 599.0), SIZE, 6.0),
        Some(ResizeEdge::BottomLeft)
    );
    assert_eq!(
        edge_at((799.0, 599.0), SIZE, 6.0),
        Some(ResizeEdge::BottomRight)
    );
}

#[test]
fn a_corner_reaches_along_both_sides() {
    assert_eq!(edge_at((10.0, 2.0), SIZE, 6.0), Some(ResizeEdge::TopLeft));
    assert_eq!(edge_at((2.0, 10.0), SIZE, 6.0), Some(ResizeEdge::TopLeft));
    assert_eq!(edge_at((20.0, 2.0), SIZE, 6.0), Some(ResizeEdge::TopLeft));
    assert_eq!(edge_at((30.0, 2.0), SIZE, 6.0), Some(ResizeEdge::Top));
    assert_eq!(
        edge_at((790.0, 598.0), SIZE, 6.0),
        Some(ResizeEdge::BottomRight)
    );
}

#[test]
fn points_outside_the_window_grab_nothing() {
    assert_eq!(edge_at((-1.0, 10.0), SIZE, 6.0), None);
    assert_eq!(edge_at((800.0, 10.0), SIZE, 6.0), None);
}
