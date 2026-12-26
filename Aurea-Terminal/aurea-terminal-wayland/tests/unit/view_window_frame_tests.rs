use crate::chrome::{CHROME_ROW_PX, FrameState, ResizeEdge};
use crate::view::{HostRequest, PointerCursor, TerminalView};

fn view() -> Option<TerminalView> {
    TerminalView::new(900, 600).ok()
}

fn click(view: &mut TerminalView, at: (f64, f64), time: u32) {
    view.pointer_moved(at.0, at.1);
    view.pointer_button(time, 0x110, true);
}

#[test]
fn the_window_controls_act_on_release_over_the_same_button() {
    let Some(mut view) = view() else { return };
    let y = f64::from(CHROME_ROW_PX) / 2.0;
    click(&mut view, (880.0, y), 100);
    assert_eq!(view.take_request(), HostRequest::None);
    view.pointer_button(120, 0x110, false);
    assert_eq!(view.take_request(), HostRequest::Close);
    click(&mut view, (820.0, y), 200);
    view.pointer_moved(300.0, y);
    view.pointer_button(220, 0x110, false);
    assert_eq!(view.take_request(), HostRequest::None);
    click(&mut view, (790.0, y), 300);
    view.pointer_button(320, 0x110, false);
    assert_eq!(view.take_request(), HostRequest::Minimize);
}

#[test]
fn empty_chrome_moves_and_double_click_maximizes() {
    let Some(mut view) = view() else { return };
    let y = f64::from(CHROME_ROW_PX) / 2.0;
    click(&mut view, (500.0, y), 1000);
    assert_eq!(view.take_request(), HostRequest::Move);
    view.pointer_button(1010, 0x110, false);
    click(&mut view, (500.0, y), 1200);
    assert_eq!(view.take_request(), HostRequest::ToggleMaximize);
}

#[test]
fn borders_resize_and_show_resize_cursors() {
    let Some(mut view) = view() else { return };
    view.pointer_moved(899.0, 300.0);
    assert_eq!(
        view.pointer_cursor(),
        PointerCursor::Resize(ResizeEdge::Right)
    );
    view.pointer_button(10, 0x110, true);
    assert_eq!(view.take_request(), HostRequest::Resize(ResizeEdge::Right));
}

#[test]
fn a_compositor_frame_disables_every_client_side_control() {
    let Some(mut view) = view() else { return };
    view.set_frame_state(FrameState {
        client_side: false,
        ..FrameState::default()
    });
    let y = f64::from(CHROME_ROW_PX) / 2.0;
    click(&mut view, (880.0, y), 100);
    view.pointer_button(120, 0x110, false);
    assert_eq!(view.take_request(), HostRequest::None);
    view.pointer_moved(899.0, 300.0);
    assert_eq!(view.pointer_cursor(), PointerCursor::Default);
    click(&mut view, (500.0, y), 400);
    assert_eq!(view.take_request(), HostRequest::None);
}

#[test]
fn a_floating_frame_paints_transparent_corners() {
    let Some(mut view) = view() else { return };
    let Some(bytes) = view.paint() else { return };
    assert_eq!(bytes[3], 0);
    view.set_frame_state(FrameState {
        client_side: false,
        ..FrameState::default()
    });
    let Some(bytes) = view.paint() else { return };
    assert_eq!(bytes[3], 255);
}
