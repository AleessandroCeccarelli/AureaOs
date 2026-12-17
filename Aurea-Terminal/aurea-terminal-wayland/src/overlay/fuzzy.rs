// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal overlays
// Copyright (C) 2026 Alessandro Ceccarelli

//! Subsequence fuzzy matching used by the command palette.

/// Score `candidate` for `query`; `None` when the query is not a subsequence.
/// Consecutive characters and word starts score higher, shorter names win ties.
pub fn fuzzy_score(query: &str, candidate: &str) -> Option<i32> {
    let wanted: Vec<char> = query
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect();
    if wanted.is_empty() {
        return Some(0);
    }
    let letters: Vec<char> = candidate.chars().collect();
    let mut next = 0;
    let mut score = 0i32;
    let mut previous: Option<usize> = None;
    for (index, letter) in letters.iter().enumerate() {
        if next < wanted.len() && letter.to_lowercase().next() == Some(wanted[next]) {
            score += 10;
            if previous.is_some_and(|last| last + 1 == index) {
                score += 15;
            }
            if index == 0 || !letters[index - 1].is_alphanumeric() {
                score += 20;
            }
            previous = Some(index);
            next += 1;
        }
    }
    (next == wanted.len()).then_some(score - letters.len() as i32)
}

#[cfg(test)]
#[path = "../../tests/unit/overlay_fuzzy_tests.rs"]
mod tests;
