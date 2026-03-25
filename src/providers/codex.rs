use super::Provider;
use crate::error::Result;
use crate::model::{NormalizedSession, ProviderKind};
use crate::pricing::PricingDb;
use std::path::PathBuf;

pub struct CodexProvider {
    base_dir: PathBuf,
}

impl CodexProvider {
    pub fn new() -> Self {
        let base = std::env::var("CODEX_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| dirs::home_dir().unwrap_or_default().join(".codex"));
        Self {
            base_dir: base.join("sessions"),
        }
    }
}

impl Provider for CodexProvider {
    fn name(&self) -> &str {
        "Codex CLI"
    }

    fn kind(&self) -> ProviderKind {
        ProviderKind::CodexCli
    }

    fn detect(&self) -> bool {
        self.base_dir.exists()
    }

    fn data_dir(&self) -> PathBuf {
        self.base_dir.clone()
    }

    fn parse_sessions(&self, _pricing: &PricingDb) -> Result<Vec<NormalizedSession>> {
        // Codex parsing not yet implemented (Phase 1 is Claude-only)
        Ok(vec![])
    }
}
