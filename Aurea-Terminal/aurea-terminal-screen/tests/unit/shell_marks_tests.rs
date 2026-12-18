use super::{ShellMark, parse_mark};

fn params(parts: &[&str]) -> Vec<Vec<u8>> {
    parts.iter().map(|part| part.as_bytes().to_vec()).collect()
}

#[test]
fn parses_the_four_marks() {
    assert_eq!(
        parse_mark(&params(&["133", "A"])),
        Some(ShellMark::PromptStart)
    );
    assert_eq!(
        parse_mark(&params(&["133", "B"])),
        Some(ShellMark::InputStart)
    );
    assert_eq!(
        parse_mark(&params(&["133", "C"])),
        Some(ShellMark::CommandStart)
    );
    assert_eq!(
        parse_mark(&params(&["133", "D", "2"])),
        Some(ShellMark::CommandEnd { exit_code: Some(2) })
    );
    assert_eq!(
        parse_mark(&params(&["133", "D"])),
        Some(ShellMark::CommandEnd { exit_code: None })
    );
}

#[test]
fn ignores_other_sequences() {
    assert_eq!(parse_mark(&params(&["8", "", "https://a"])), None);
    assert_eq!(parse_mark(&params(&["133", "Z"])), None);
    assert_eq!(parse_mark(&params(&["133"])), None);
}
