use super::ToplevelStates;

fn array(values: &[u32]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_ne_bytes())
        .collect()
}

#[test]
fn states_are_read_from_the_array() {
    let states = ToplevelStates::parse(&array(&[1, 4]));
    assert!(states.maximized && !states.fullscreen && !states.tiled);
    let states = ToplevelStates::parse(&array(&[2]));
    assert!(states.fullscreen);
    assert!(ToplevelStates::parse(&array(&[6])).tiled);
    assert_eq!(
        ToplevelStates::parse(&array(&[4, 3])),
        ToplevelStates::default()
    );
}

#[test]
fn a_truncated_array_is_ignored() {
    assert_eq!(ToplevelStates::parse(&[1, 0]), ToplevelStates::default());
}

#[test]
fn the_decoration_mode_decides_who_draws_the_frame() {
    let states = ToplevelStates::parse(&array(&[1]));
    assert!(!states.frame(true).client_side);
    let frame = states.frame(false);
    assert!(frame.client_side && frame.maximized);
}
