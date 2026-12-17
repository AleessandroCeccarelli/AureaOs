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
