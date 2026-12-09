// SPDX-License-Identifier: GPL-3.0-or-later
use std::{collections::HashSet, fmt};
use crate::{CompletionCandidate, CompletionProvider, CompletionRequest, CompletionSettings, ProviderId, ProviderKind};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CompletionError {
    InvalidCursor,
    DuplicateProvider(ProviderId),
    ProviderFailed { provider: ProviderId, message: String },
}
impl fmt::Display for CompletionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCursor => f.write_str("cursor is not a valid UTF-8 boundary"),
            Self::DuplicateProvider(id) => write!(f, "duplicate completion provider: {}", id.as_str()),
            Self::ProviderFailed { provider, message } => write!(f, "completion provider {} failed: {message}", provider.as_str()),
        }
    }
}
impl std::error::Error for CompletionError {}
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CompletionResult { pub candidates: Vec<CompletionCandidate>, pub providers_used: Vec<ProviderId> }
#[derive(Default)]
pub struct CompletionEngine { providers: Vec<Box<dyn CompletionProvider>> }
impl CompletionEngine {
    pub fn new() -> Self { Self::default() }
    pub fn register(&mut self, provider: impl CompletionProvider + 'static) -> Result<(), CompletionError> {
        let id = provider.id();
        if self.providers.iter().any(|existing| existing.id() == id) { return Err(CompletionError::DuplicateProvider(id)); }
        self.providers.push(Box::new(provider));
        Ok(())
    }
    pub fn complete(&self, request: &CompletionRequest, settings: &CompletionSettings) -> Result<CompletionResult, CompletionError> {
        if !request.validate() { return Err(CompletionError::InvalidCursor); }
        if !settings.enabled { return Ok(CompletionResult::default()); }
        let mut result = CompletionResult::default();
        let mut seen = HashSet::new();
        for provider in &self.providers {
            if provider.kind() == ProviderKind::AureaIntelligence && !settings.aurea_intelligence_enabled { continue; }
            let candidates = provider.complete(request).map_err(|error| CompletionError::ProviderFailed { provider: provider.id(), message: error.to_string() })?;
            result.providers_used.push(provider.id());
            for candidate in candidates {
                if seen.insert((candidate.insert.clone(), candidate.kind)) { result.candidates.push(candidate); }
            }
        }
        result.candidates.sort_by(|a,b| b.score.cmp(&a.score).then_with(|| a.display.to_lowercase().cmp(&b.display.to_lowercase())));
        result.candidates.truncate(settings.max_candidates);
        Ok(result)
    }
}
