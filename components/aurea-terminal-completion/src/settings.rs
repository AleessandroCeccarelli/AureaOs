// SPDX-License-Identifier: GPL-3.0-or-later

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PrivacyMode {
    /// Local providers only. No command text leaves the machine.
    #[default]
    LocalOnly,
    /// AI providers may receive the current command line after explicit opt-in.
    AiOptIn,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompletionSettings {
    pub enabled: bool,
    pub inline_suggestions: bool,
    pub tab_completion: bool,
    pub history_suggestions: bool,
    pub ai_enabled: bool,
    pub privacy: PrivacyMode,
    pub max_candidates: usize,
}

impl Default for CompletionSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            inline_suggestions: true,
            tab_completion: true,
            history_suggestions: true,
            ai_enabled: false,
            privacy: PrivacyMode::LocalOnly,
            max_candidates: 12,
        }
    }
}

impl CompletionSettings {
    pub fn allows_ai(&self) -> bool {
        self.enabled && self.ai_enabled && self.privacy == PrivacyMode::AiOptIn
    }
}
