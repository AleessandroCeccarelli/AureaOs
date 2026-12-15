// SPDX-License-Identifier: GPL-3.0-or-later
use crate::{
    CompletionCandidate, CompletionError, CompletionKind, CompletionProvider, CompletionRequest,
    InsertMode, ProviderId, ProviderKind, SessionHistory,
};
const MAX_HISTORY_CANDIDATES: usize = 64;
const HISTORY_SCORE: i32 = 700;
/// Suggestions are restricted to the store belonging to the active terminal tab.
pub struct HistoryCompletionProvider {
    id: ProviderId,
    history: SessionHistory,
    max_candidates: usize,
}
impl HistoryCompletionProvider {
    pub fn new(history: SessionHistory) -> Self {
        Self::with_limit(history, MAX_HISTORY_CANDIDATES)
    }
    pub fn with_limit(history: SessionHistory, max_candidates: usize) -> Self {
        Self {
            id: ProviderId::new("session-history").expect("static provider id is valid"),
            history,
            max_candidates: max_candidates.clamp(1, MAX_HISTORY_CANDIDATES),
        }
    }
}
impl CompletionProvider for HistoryCompletionProvider {
    fn id(&self) -> ProviderId {
        self.id.clone()
    }
    fn kind(&self) -> ProviderKind {
        ProviderKind::History
    }
    fn complete(
        &self,
        request: &CompletionRequest,
    ) -> Result<Vec<CompletionCandidate>, CompletionError> {
        // A full-line history replacement is safe only when the cursor is at the
        // end. Mid-line completion must remain the shell's responsibility.
        if request.cursor.0 != request.line.len() {
            return Ok(Vec::new());
        }
        let prefix = request.line.trim();
        if prefix.is_empty() {
            return Ok(Vec::new());
        }
        Ok(self
            .history
            .matching_prefix(prefix, self.max_candidates)
            .into_iter()
            .enumerate()
            .map(|(i, e)| {
                let mut c =
                    CompletionCandidate::new(e.command.clone(), e.command, CompletionKind::History)
                        .with_description("Comando usato in questa sessione")
                        .with_score(HISTORY_SCORE.saturating_sub(i as i32));
                c.replace_start = 0;
                c.insert_mode = InsertMode::ReplacePrefix;
                c.identity = Some(format!("history:{}", e.sequence));
                c
            })
            .collect())
    }
}
#[cfg(test)]
#[path = "../tests/unit/history_provider_tests.rs"]
mod tests;
