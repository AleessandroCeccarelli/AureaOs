// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Screen Model
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shell integration marks (OSC 133): prompt start, command start and finish.

/// Most events kept between two drains, so a noisy program cannot grow memory.
pub(crate) const MAX_PENDING_EVENTS: usize = 64;

/// A command lifecycle event reported by the shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellEvent {
    /// The user submitted a command and its output begins (133;C).
    CommandStarted,
    /// The command ended (133;D), with its exit status when the shell sent one.
    CommandFinished { exit_code: Option<i32> },
}

/// A parsed OSC 133 mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShellMark {
    PromptStart,
    InputStart,
    CommandStart,
    CommandEnd { exit_code: Option<i32> },
}

/// Parse `133;<kind>[;<argument>]`; `None` for anything else.
pub(crate) fn parse_mark(params: &[Vec<u8>]) -> Option<ShellMark> {
    if params.first().map(Vec::as_slice) != Some(b"133") {
        return None;
    }
    let kind = params.get(1)?;
    match kind.first()? {
        b'A' => Some(ShellMark::PromptStart),
        b'B' => Some(ShellMark::InputStart),
        b'C' => Some(ShellMark::CommandStart),
        b'D' => {
            let exit_code = params
                .get(2)
                .and_then(|value| std::str::from_utf8(value).ok())
                .and_then(|value| value.trim().parse().ok());
            Some(ShellMark::CommandEnd { exit_code })
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "../tests/unit/shell_marks_tests.rs"]
mod tests;
