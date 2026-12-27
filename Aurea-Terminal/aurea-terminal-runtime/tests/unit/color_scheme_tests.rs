use super::TerminalColorScheme as S;

#[test]
fn keys_round_trip_and_are_unique() {
    for scheme in S::ALL {
        assert_eq!(S::from_key(scheme.key()), Some(scheme));
    }
    assert_eq!(S::from_key("nope"), None);
}

#[test]
fn stepping_wraps_in_both_directions() {
    assert_eq!(S::Aurea.step(true), S::Campbell);
    assert_eq!(S::SolarizedLight.step(true), S::Aurea);
    assert_eq!(S::Aurea.step(false), S::SolarizedLight);
}
