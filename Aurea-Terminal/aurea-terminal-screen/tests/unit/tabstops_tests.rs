use crate::tabstops::TabStops;

#[test]
fn default_stops_every_eight_columns() {
    let stops = TabStops::new(20);
    assert_eq!(stops.forward(0, 1), 8);
    assert_eq!(stops.forward(8, 1), 16);
    assert_eq!(stops.forward(16, 1), 19);
    assert_eq!(stops.forward(0, 2), 16);
}

#[test]
fn backward_stops_at_previous_stop_or_column_zero() {
    let stops = TabStops::new(20);
    assert_eq!(stops.backward(10, 1), 8);
    assert_eq!(stops.backward(8, 1), 0);
    assert_eq!(stops.backward(3, 1), 0);
}

#[test]
fn set_and_clear_change_the_stop_list() {
    let mut stops = TabStops::new(20);
    stops.set(4);
    assert_eq!(stops.forward(0, 1), 4);
    stops.clear(8);
    assert_eq!(stops.forward(4, 1), 16);
    stops.clear_all();
    assert_eq!(stops.forward(0, 1), 19);
    stops.reset();
    assert_eq!(stops.forward(0, 1), 8);
}

#[test]
fn resize_keeps_custom_stops_and_adds_defaults() {
    let mut stops = TabStops::new(10);
    stops.set(3);
    stops.resize(20);
    assert_eq!(stops.forward(0, 1), 3);
    assert_eq!(stops.forward(9, 1), 16);
    stops.resize(5);
    assert_eq!(stops.forward(3, 1), 4);
}
