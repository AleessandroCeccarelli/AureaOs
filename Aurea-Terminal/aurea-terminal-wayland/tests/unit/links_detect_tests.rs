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

fn linked(text: &str, target: &str) -> Vec<Cell> {
    let mut cells = row(text);
    for cell in &mut cells {
        cell.link = Some(target.into());
    }
    cells
}

#[test]
fn an_osc_8_link_covers_its_whole_label_even_without_a_visible_url() {
    let mut cells = row("go ");
    cells.extend(linked("our docs", "https://aureaos.org/docs"));
    cells.extend(row(" now"));
    let link = link_at(&cells, 6).expect("link");
    assert_eq!(link.url, "https://aureaos.org/docs");
    assert_eq!((link.start, link.end), (3, 11));
    assert_eq!(link_at(&cells, 1), None);
    assert_eq!(link_at(&cells, 12), None);
}

#[test]
fn the_declared_target_wins_over_a_url_written_in_the_label() {
    let cells = linked("https://decoy.example", "https://real.example");
    assert_eq!(
        link_at(&cells, 3).expect("link").url,
        "https://real.example"
    );
}

#[test]
fn two_adjacent_links_stay_separate() {
    let mut cells = linked("ab", "https://one.example");
    cells.extend(linked("cd", "https://two.example"));
    let first = link_at(&cells, 1).expect("link");
    let second = link_at(&cells, 2).expect("link");
    assert_eq!((first.start, first.end), (0, 2));
    assert_eq!((second.start, second.end), (2, 4));
}

#[test]
fn the_second_half_of_a_wide_character_belongs_to_the_link() {
    use aurea_terminal_screen::CellWidth;
    let mut wide = Cell::blank(CellAttributes::default());
    wide.text = "日".into();
    wide.width = CellWidth::Double;
    wide.link = Some("https://example.org".into());
    let continuation = Cell::continuation(CellAttributes::default());
    let cells = vec![wide, continuation];
    let link = link_at(&cells, 1).expect("link");
    assert_eq!((link.start, link.end), (0, 2));
}
