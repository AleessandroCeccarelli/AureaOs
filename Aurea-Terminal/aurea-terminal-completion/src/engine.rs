// SPDX-License-Identifier: GPL-3.0-or-later

use std::{collections::HashSet, fmt};

use crate::{
    CompletionCandidate, CompletionProvider, CompletionRequest, CompletionSettings, ProviderId,
    ProviderKind,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CompletionError {
    InvalidCursor,
    DuplicateProvider(ProviderId),
    ProviderFailed {
        provider: ProviderId,
        message: String,
    },
}

impl fmt::Display for CompletionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCursor => f.write_str("cursor is not a valid UTF-8 boundary"),
            Self::DuplicateProvider(id) => {
                write!(f, "duplicate completion provider: {}", id.as_str())
            }
            Self::ProviderFailed { provider, message } => {
                write!(
                    f,
                    "completion provider {} failed: {message}",
                    provider.as_str()
                )
            }
        }
    }
}

impl std::error::Error for CompletionError {}

/// A provider-local failure. It is diagnostic information, not a fatal
/// completion error: successful providers still contribute their candidates.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProviderDiagnostic {
    pub provider: ProviderId,
    pub message: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CompletionResult {
    pub candidates: Vec<CompletionCandidate>,
    pub providers_used: Vec<ProviderId>,
    pub diagnostics: Vec<ProviderDiagnostic>,
}

#[derive(Default)]
pub struct CompletionEngine {
    providers: Vec<Box<dyn CompletionProvider>>,
}

impl CompletionEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(
        &mut self,
        provider: impl CompletionProvider + 'static,
    ) -> Result<(), CompletionError> {
        let id = provider.id();
        if self.providers.iter().any(|existing| existing.id() == id) {
            return Err(CompletionError::DuplicateProvider(id));
        }
        self.providers.push(Box::new(provider));
        Ok(())
    }

    pub fn complete(
        &self,
        request: &CompletionRequest,
        settings: &CompletionSettings,
    ) -> Result<CompletionResult, CompletionError> {
        if !request.validate() {
            return Err(CompletionError::InvalidCursor);
        }
        if !settings.enabled
            || (request.explicit && !settings.tab_completion)
            || (!request.explicit && !settings.inline_suggestions)
        {
            return Ok(CompletionResult::default());
        }

        let mut result = CompletionResult::default();
        let mut seen = HashSet::new();

        for provider in &self.providers {
            if provider.kind() == ProviderKind::AureaIntelligence
                && !settings.aurea_intelligence_enabled
            {
                continue;
            }
            if provider.kind() == ProviderKind::History && !settings.history_suggestions {
                continue;
            }

            let provider_id = provider.id();
            let candidates = match provider.complete(request) {
                Ok(candidates) => candidates,
                Err(error) => {
                    result.diagnostics.push(ProviderDiagnostic {
                        provider: provider_id,
                        message: error.to_string(),
                    });
                    continue;
                }
            };

            result.providers_used.push(provider_id);
            for candidate in candidates {
                if seen.insert((candidate.insert.clone(), candidate.kind)) {
                    result.candidates.push(candidate);
                }
            }
        }

        result.candidates.sort_by(|left, right| {
            right.score.cmp(&left.score).then_with(|| {
                left.display
                    .to_lowercase()
                    .cmp(&right.display.to_lowercase())
            })
        });
        result.candidates.truncate(
            settings
                .max_candidates
                .min(crate::settings::MAX_COMPLETION_CANDIDATES),
        );
        Ok(result)
    }
}

#[cfg(test)]
#[path = "../tests/unit/engine_tests.rs"]
mod tests;
