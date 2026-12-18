use aurea_terminal_screen::{Cell, CellAttributes};

use super::link_at;

fn row(text: &str) -> Vec<Cell> {
    text.chars()
        .map(|character| {
            let mut cell = Cell::blank(CellAttributes::default());
            cell.text = character.to_string();
            cell
        })
        .collect()
}

#[test]
fn finds_a_url_under_the_column() {
    let cells = row("see https://aureaos.org/docs for more");
    let link = link_at(&cells, 10).expect("link");
    assert_eq!(link.url, "https://aureaos.org/docs");
    assert_eq!((link.start, link.end), (4, 28));
    assert_eq!(link_at(&cells, 1), None);
    assert_eq!(link_at(&cells, 30), None);
}

#[test]
fn trailing_punctuation_is_not_part_of_the_url() {
    let cells = row("(https://a.org/x).");
    assert_eq!(link_at(&cells, 5).unwrap().url, "https://a.org/x");
    let cells = row("go to http://a.org/x, then");
    assert_eq!(link_at(&cells, 8).unwrap().url, "http://a.org/x");
}

#[test]
fn balanced_parentheses_stay() {
    let cells = row("https://en.wikipedia.org/wiki/Rust_(language)");
    assert!(link_at(&cells, 3).unwrap().url.ends_with("(language)"));
}

#[test]
fn bare_scheme_is_not_a_link() {
    assert_eq!(link_at(&row("https://"), 2), None);
}
