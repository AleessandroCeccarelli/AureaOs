// SPDX-License-Identifier: GPL-3.0-or-later

/// Maximum number of candidates returned by one completion request.
pub const MAX_COMPLETION_CANDIDATES: usize = 64;

/// Terminal completion preferences. System AI privacy and authorization policy
/// belongs to Aurea Intelligence, not to the terminal.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompletionSettings {
    pub enabled: bool,
    pub inline_suggestions: bool,
    pub tab_completion: bool,
    pub history_suggestions: bool,
    /// Reserved system integration switch; false until the Aurea Intelligence
    /// adapter is implemented and authorized by the system.
    pub aurea_intelligence_enabled: bool,
    pub max_candidates: usize,
}

impl Default for CompletionSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            inline_suggestions: true,
            tab_completion: true,
            history_suggestions: true,
            aurea_intelligence_enabled: false,
            max_candidates: 12,
        }
    }
}
