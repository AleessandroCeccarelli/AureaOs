use crate::clipboard::ClipboardHistoryEntryId;
use crate::desktop::DockPresentationRect;
use crate::desktop_interaction::clipboard_history_layout::{
    ClipboardFlyoutHit, clear_rect, flyout_rect, hit_test, row_rect, toggle_rect,
};
use crate::desktop_interaction::{
    CLIPBOARD_PANEL_MAX_ENTRIES, ClipboardHistoryPanelController, ClipboardHistoryPanelRequest,
    ClipboardPanelHighlight,
};

fn id(n: u64) -> ClipboardHistoryEntryId {
    ClipboardHistoryEntryId::from_service(n)
}

fn panel() -> DockPresentationRect {
    DockPresentationRect {
        x: 100.0,
        y: 200.0,
        width: 640.0,
        height: 468.0,
    }
}

#[test]
fn publish_bounds_and_flattens_previews() {
    let c = ClipboardHistoryPanelController::default();
    c.publish(
        true,
        (0..40).map(|n| (id(n), format!("a\nb\t{}", "x".repeat(400)))),
    );
    let s = c.snapshot();
    assert!(s.enabled);
    assert_eq!(s.entries.len(), CLIPBOARD_PANEL_MAX_ENTRIES);
    assert!(!s.entries[0].preview.contains('\n'));
    assert!(s.entries[0].preview.chars().count() <= 160);
}

#[test]
fn opening_requests_refresh_once_and_requests_drain() {
    let c = ClipboardHistoryPanelController::default();
    assert!(c.toggle());
    c.set_open(true);
    c.request(ClipboardHistoryPanelRequest::Clear);
    assert_eq!(
        c.take_requests(),
        vec![
            ClipboardHistoryPanelRequest::Refresh,
            ClipboardHistoryPanelRequest::Clear
        ]
    );
    assert!(c.take_requests().is_empty());
    assert!(!c.toggle());
}

#[test]
fn request_queue_is_bounded() {
    let c = ClipboardHistoryPanelController::default();
    for _ in 0..100 {
        c.request(ClipboardHistoryPanelRequest::Clear);
    }
    assert_eq!(c.take_requests().len(), 16);
}

#[test]
fn toggle_sits_inside_panel_top_right() {
    let t = toggle_rect(panel());
    assert!(panel().contains((t.x, t.y)));
    assert!(t.x + t.width <= panel().x + panel().width);
}

#[test]
fn flyout_opens_right_or_falls_back_left() {
    let right = flyout_rect(panel(), (1920.0, 1080.0)).unwrap();
    assert!(right.x >= panel().x + panel().width);
    let wide = DockPresentationRect {
        x: 500.0,
        ..panel()
    };
    let left = flyout_rect(wide, (1200.0, 1080.0)).unwrap();
    assert!(left.x + left.width <= wide.x);
    assert!(flyout_rect(panel(), (f32::NAN, 1080.0)).is_none());
}

#[test]
fn hit_testing_resolves_clear_rows_and_enable() {
    let f = flyout_rect(panel(), (1920.0, 1080.0)).unwrap();
    let c = clear_rect(f);
    assert_eq!(
        hit_test(f, (c.x + 1.0, c.y + 1.0), true, 3),
        Some(ClipboardFlyoutHit::Clear)
    );
    let r1 = row_rect(f, 1).unwrap();
    assert_eq!(
        hit_test(f, (r1.x + 2.0, r1.y + 2.0), true, 3),
        Some(ClipboardFlyoutHit::Row(1))
    );
    let r5 = row_rect(f, 5).unwrap();
    assert_eq!(
        hit_test(f, (r5.x + 2.0, r5.y + 2.0), true, 3),
        Some(ClipboardFlyoutHit::Background)
    );
    assert_eq!(
        hit_test(f, (f.x + 10.0, f.y + 100.0), false, 0),
        Some(ClipboardFlyoutHit::Enable)
    );
    assert_eq!(hit_test(f, (0.0, 0.0), true, 3), None);
}

#[test]
fn flyout_follows_the_launcher_visibility_with_a_short_grace_period() {
    let c = ClipboardHistoryPanelController::default();
    c.set_open(true);
    // Win+V opens the flyout before the Launcher has appeared.
    c.sync_launcher_visibility(false);
    assert!(c.is_open());
    c.sync_launcher_visibility(true);
    assert!(c.is_open());
    std::thread::sleep(std::time::Duration::from_millis(800));
    c.sync_launcher_visibility(false);
    assert!(!c.is_open());
}

#[test]
fn highlight_is_clamped_and_keyboard_navigation_walks_the_rows() {
    let c = ClipboardHistoryPanelController::default();
    c.publish(true, (1..=3).map(|n| (id(n), format!("v{n}"))));
    assert!(c.set_highlight(Some(ClipboardPanelHighlight::Row(1))));
    assert!(!c.set_highlight(Some(ClipboardPanelHighlight::Row(1))));
    // Out-of-range rows are dropped rather than stored.
    assert!(c.set_highlight(Some(ClipboardPanelHighlight::Row(9))));
    assert_eq!(c.snapshot().highlight, None);
    c.move_highlight(1);
    assert_eq!(
        c.snapshot().highlight,
        Some(ClipboardPanelHighlight::Row(0))
    );
    c.move_highlight(1);
    c.move_highlight(1);
    c.move_highlight(1);
    assert_eq!(
        c.snapshot().highlight,
        Some(ClipboardPanelHighlight::Row(2))
    );
    assert_eq!(c.highlighted_entry(), Some(id(3)));
    c.move_highlight(-5);
    assert_eq!(c.highlighted_entry(), Some(id(1)));
    // A republished, shorter list drops a highlight that no longer exists.
    c.publish(true, [(id(1), "only".to_owned())]);
    c.set_highlight(Some(ClipboardPanelHighlight::Row(0)));
    c.publish(true, Vec::<(ClipboardHistoryEntryId, String)>::new());
    assert_eq!(c.snapshot().highlight, None);
    // The call to action exists only while history is off.
    c.publish(false, Vec::<(ClipboardHistoryEntryId, String)>::new());
    assert!(c.set_highlight(Some(ClipboardPanelHighlight::Enable)));
    c.set_highlight(Some(ClipboardPanelHighlight::Clear));
    assert_eq!(c.snapshot().highlight, None);
}

#[test]
fn search_text_is_bounded_asks_for_a_refresh_and_ends_with_the_flyout() {
    let c = ClipboardHistoryPanelController::default();
    c.set_open(true);
    c.take_requests();
    assert!(c.set_search_query(&format!("a\u{7}{}", "b".repeat(200))));
    assert!(!c.set_search_query(&c.search_query()));
    let query = c.search_query();
    assert_eq!(query.chars().count(), super::CLIPBOARD_PANEL_SEARCH_CHARS);
    assert!(!query.contains('\u{7}'));
    assert_eq!(c.take_requests(), [ClipboardHistoryPanelRequest::Search]);
    c.publish(true, [(id(1), "x".to_owned())]);
    assert_eq!(c.snapshot().search_query, query);
    c.set_open(false);
    assert!(c.snapshot().search_query.is_empty());
}

#[test]
fn pins_are_carried_into_the_snapshot() {
    let c = ClipboardHistoryPanelController::default();
    c.publish_with_pins(
        true,
        [
            (id(1), "a".to_owned(), true),
            (id(2), "b".to_owned(), false),
        ],
    );
    let s = c.snapshot();
    assert!(s.entries[0].pinned && !s.entries[1].pinned);
}
