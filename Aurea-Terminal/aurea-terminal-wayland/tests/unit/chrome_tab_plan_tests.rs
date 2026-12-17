use super::tab_strip_plan;
use crate::TerminalPalette;
use crate::chrome::{TAB_STRIP_ROWS, TabLayout, TabSpec};

#[test]
fn plan_has_strip_rows_full_width_and_titles() {
    let tabs = vec![TabSpec {
        id: 1u64,
        title: "bash".into(),
        active: true,
    }];
    let layout = TabLayout::compute(&tabs, 60);
    let plan = tab_strip_plan(&layout, 60, TerminalPalette::dark());
    assert_eq!(plan.rows.len(), usize::from(TAB_STRIP_ROWS));
    assert!(plan.rows.iter().all(|row| row.cells.len() == 60));
    let text: String = plan.rows[1].cells.iter().map(|c| c.text.as_str()).collect();
    assert!(text.contains("bash"));
    assert!(text.contains('+'));
    assert!(text.contains('×'));
}

#[test]
fn long_titles_are_truncated_with_ellipsis() {
    let tabs = vec![TabSpec {
        id: 1u64,
        title: "a-very-long-working-directory-name".into(),
        active: false,
    }];
    let layout = TabLayout::compute(&tabs, 60);
    let plan = tab_strip_plan(&layout, 60, TerminalPalette::dark());
    let text: String = plan.rows[1].cells.iter().map(|c| c.text.as_str()).collect();
    assert!(text.contains('…'));
}
