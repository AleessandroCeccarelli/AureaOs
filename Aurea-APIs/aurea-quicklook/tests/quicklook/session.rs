// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Quick Look
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_quicklook::{Effect, Key, PreviewKind, QuickLook, QuickLookItem};

fn items(count: usize) -> Vec<QuickLookItem> {
    (0..count)
        .map(|n| QuickLookItem::file(format!("/home/a/file{n}.txt"), Some(PreviewKind::Text)))
        .collect()
}

#[test]
fn space_opens_on_the_first_item_and_space_again_closes() {
    let mut quick_look = QuickLook::new();
    assert!(!quick_look.is_open());
    assert_eq!(quick_look.press_space(items(3)), Effect::Show(0));
    assert!(quick_look.is_open());
    let (item, index, total) = quick_look.current().unwrap();
    assert_eq!(
        (item.path.to_str().unwrap(), index, total),
        ("/home/a/file0.txt", 0, 3)
    );
    assert_eq!(quick_look.press_space(items(3)), Effect::Close);
    assert!(!quick_look.is_open());
    assert!(quick_look.current().is_none());
}

#[test]
fn space_with_nothing_selected_does_nothing() {
    let mut quick_look = QuickLook::new();
    assert_eq!(quick_look.press_space(Vec::new()), Effect::Ignored);
    assert!(!quick_look.is_open());
}

#[test]
fn escape_and_space_close_while_open() {
    for key in [Key::Escape, Key::Space] {
        let mut quick_look = QuickLook::new();
        quick_look.press_space(items(1));
        assert_eq!(quick_look.handle_key(key), Effect::Close);
        assert!(!quick_look.is_open());
    }
}

#[test]
fn arrows_step_through_the_selection_and_stop_at_the_ends() {
    let mut quick_look = QuickLook::new();
    quick_look.press_space(items(3));
    assert_eq!(quick_look.handle_key(Key::Left), Effect::Show(0));
    assert_eq!(quick_look.handle_key(Key::Right), Effect::Show(1));
    assert_eq!(quick_look.handle_key(Key::Down), Effect::Show(2));
    assert_eq!(quick_look.handle_key(Key::Right), Effect::Show(2));
    assert_eq!(quick_look.handle_key(Key::Up), Effect::Show(1));
    assert!(quick_look.is_open());
}

#[test]
fn keys_do_nothing_when_closed() {
    let mut quick_look = QuickLook::new();
    for key in [Key::Space, Key::Escape, Key::Left, Key::Right] {
        assert_eq!(quick_look.handle_key(key), Effect::Ignored);
    }
}

#[test]
fn the_preview_follows_the_file_managers_selection_and_closes_when_it_empties() {
    let mut quick_look = QuickLook::new();
    assert_eq!(quick_look.selection_changed(items(2), 0), Effect::Ignored);
    quick_look.press_space(items(1));
    assert_eq!(quick_look.selection_changed(items(5), 3), Effect::Show(3));
    assert_eq!(quick_look.current().unwrap().1, 3);
    assert_eq!(quick_look.selection_changed(items(2), 9), Effect::Show(1));
    assert_eq!(quick_look.selection_changed(Vec::new(), 0), Effect::Close);
    assert!(!quick_look.is_open());
}

#[test]
fn folders_and_unknown_files_can_be_previewed_as_information_cards() {
    let mut quick_look = QuickLook::new();
    let selection = vec![
        QuickLookItem::folder("/home/a/Documents"),
        QuickLookItem::file("/home/a/blob.bin", None),
    ];
    assert_eq!(quick_look.press_space(selection), Effect::Show(0));
    let (item, _, _) = quick_look.current().unwrap();
    assert!(item.is_folder && item.kind.is_none());
    quick_look.handle_key(Key::Right);
    let (item, _, _) = quick_look.current().unwrap();
    assert!(!item.is_folder && item.kind.is_none());
}
