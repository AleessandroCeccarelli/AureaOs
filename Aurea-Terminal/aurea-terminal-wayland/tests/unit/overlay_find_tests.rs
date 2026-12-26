use super::FindState;

#[test]
fn counter_is_blank_until_something_is_typed() {
    let mut find = FindState::default();
    assert_eq!(find.counter(), "");
    find.push_text("err");
    assert_eq!(find.counter(), "0/0");
    find.backspace();
    assert_eq!(find.query(), "er");
}

#[test]
fn the_modes_toggle_independently_and_survive_reopening() {
    let mut find = FindState::default();
    assert_eq!(find.options(), Default::default());
    find.toggle_case();
    find.toggle_regex();
    let options = find.options();
    assert!(options.case_sensitive && options.regex && !options.whole_word);
    let reopened = FindState::with("abc".into(), options);
    assert_eq!(reopened.query(), "abc");
    assert_eq!(reopened.options(), options);
    find.toggle_regex();
    assert!(!find.options().regex);
}
