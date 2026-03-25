pub mod claude;
pub mod codex;

use crate::error::Result;
use crate::model::{NormalizedSession, ProviderKind};
use crate::pricing::PricingDb;
use std::path::PathBuf;

#[allow(dead_code)]
pub trait Provider {
    fn name(&self) -> &str;
    fn kind(&self) -> ProviderKind;
    fn detect(&self) -> bool;
    fn data_dir(&self) -> PathBuf;
    fn parse_sessions(&self, pricing: &PricingDb) -> Result<Vec<NormalizedSession>>;
}

/// Auto-detect available providers and parse all sessions.
pub fn load_all_sessions(pricing: &PricingDb) -> Result<Vec<NormalizedSession>> {
    let providers: Vec<Box<dyn Provider>> = vec![
        Box::new(claude::ClaudeProvider::new()),
        Box::new(codex::CodexProvider::new()),
    ];

    let mut all_sessions = Vec::new();
    let mut found_any = false;

    for provider in &providers {
        if provider.detect() {
            found_any = true;
            match provider.parse_sessions(pricing) {
                Ok(sessions) => {
                    all_sessions.extend(sessions);
                }
                Err(e) => {
                    eprintln!("Warning: Error parsing {} sessions: {}", provider.name(), e);
                }
            }
        }
    }

    if !found_any {
        return Err(crate::error::OpenSpendError::NoData);
    }

    // Sort by start time
    all_sessions.sort_by(|a, b| a.start_time.cmp(&b.start_time));

    Ok(all_sessions)
}
