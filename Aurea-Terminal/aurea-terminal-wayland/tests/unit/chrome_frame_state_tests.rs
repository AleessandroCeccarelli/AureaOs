use super::FrameState;

#[test]
fn a_floating_window_with_its_own_frame_is_rounded_and_resizable() {
    let state = FrameState::default();
    assert!(state.rounded() && state.shows_caption());
    assert!(state.resizable_by_edge() && state.drags_from_chrome());
}

#[test]
fn maximized_and_tiled_windows_are_square_and_fixed() {
    for state in [
        FrameState {
            maximized: true,
            ..FrameState::default()
        },
        FrameState {
            tiled: true,
            ..FrameState::default()
        },
    ] {
        assert!(!state.rounded());
        assert!(!state.resizable_by_edge());
    }
    assert!(
        FrameState {
            maximized: true,
            ..FrameState::default()
        }
        .shows_caption()
    );
}

#[test]
fn fullscreen_hides_every_part_of_the_frame() {
    let state = FrameState {
        fullscreen: true,
        ..FrameState::default()
    };
    assert!(!state.rounded() && !state.shows_caption());
    assert!(!state.resizable_by_edge() && !state.drags_from_chrome());
}

#[test]
fn a_compositor_frame_means_no_frame_of_our_own() {
    let state = FrameState {
        client_side: false,
        ..FrameState::default()
    };
    assert!(!state.rounded() && !state.shows_caption());
    assert!(!state.resizable_by_edge() && !state.drags_from_chrome());
}
