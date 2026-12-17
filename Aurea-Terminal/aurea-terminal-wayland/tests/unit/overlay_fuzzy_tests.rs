use super::fuzzy_score;

#[test]
fn empty_query_matches_everything() {
    assert_eq!(fuzzy_score("", "New tab"), Some(0));
}

#[test]
fn non_subsequences_do_not_match() {
    assert_eq!(fuzzy_score("xyz", "New tab"), None);
    assert_eq!(fuzzy_score("tabn", "New tab"), None);
}

#[test]
fn word_starts_and_runs_beat_scattered_letters() {
    let tight = fuzzy_score("nt", "New tab").unwrap();
    let scattered = fuzzy_score("nt", "Clear scrollback in terminal").unwrap();
    assert!(tight > scattered);
    assert!(fuzzy_score("NEW", "New tab").is_some());
}
