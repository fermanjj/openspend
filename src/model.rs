use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Serialize)]
pub struct NormalizedTurn {
    pub timestamp: DateTime<Utc>,
    pub model: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_write_tokens: u64,
    pub cache_read_tokens: u64,
    pub cost_usd: f64,
    pub turn_index: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct NormalizedSession {
    pub id: String,
    pub provider: ProviderKind,
    pub project: Option<String>,
    pub turns: Vec<NormalizedTurn>,
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    pub total_cost: f64,
}

impl NormalizedSession {
    pub fn duration_minutes(&self) -> f64 {
        let dur = self.end_time - self.start_time;
        dur.num_seconds() as f64 / 60.0
    }

    pub fn total_input_tokens(&self) -> u64 {
        self.turns.iter().map(|t| t.input_tokens).sum()
    }

    pub fn total_output_tokens(&self) -> u64 {
        self.turns.iter().map(|t| t.output_tokens).sum()
    }

    pub fn total_cache_read_tokens(&self) -> u64 {
        self.turns.iter().map(|t| t.cache_read_tokens).sum()
    }

    pub fn total_cache_write_tokens(&self) -> u64 {
        self.turns.iter().map(|t| t.cache_write_tokens).sum()
    }

    pub fn total_tokens(&self) -> u64 {
        self.turns
            .iter()
            .map(|t| t.input_tokens + t.output_tokens + t.cache_read_tokens + t.cache_write_tokens)
            .sum()
    }

    pub fn avg_output_tokens_per_turn(&self) -> f64 {
        if self.turns.is_empty() {
            return 0.0;
        }
        self.total_output_tokens() as f64 / self.turns.len() as f64
    }

    pub fn primary_model(&self) -> &str {
        // Most-used model in the session
        if self.turns.is_empty() {
            return "unknown";
        }
        let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        for t in &self.turns {
            *counts.entry(t.model.as_str()).or_default() += 1;
        }
        counts
            .into_iter()
            .max_by_key(|(_, c)| *c)
            .map(|(m, _)| m)
            .unwrap_or("unknown")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum ProviderKind {
    ClaudeCode,
    CodexCli,
}

impl fmt::Display for ProviderKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProviderKind::ClaudeCode => write!(f, "Claude Code"),
            ProviderKind::CodexCli => write!(f, "Codex CLI"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Info,
    Warning,
    Critical,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Severity::Info => write!(f, "INFO"),
            Severity::Warning => write!(f, "WARNING"),
            Severity::Critical => write!(f, "CRITICAL"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Complexity {
    Simple,
    Moderate,
    Complex,
}

impl fmt::Display for Complexity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Complexity::Simple => write!(f, "Simple"),
            Complexity::Moderate => write!(f, "Moderate"),
            Complexity::Complex => write!(f, "Complex"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModelTier {
    Economy,
    Standard,
    Premium,
}

impl fmt::Display for ModelTier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModelTier::Economy => write!(f, "Economy"),
            ModelTier::Standard => write!(f, "Standard"),
            ModelTier::Premium => write!(f, "Premium"),
        }
    }
}

pub fn model_tier(model: &str) -> ModelTier {
    let m = model.to_lowercase();
    if m.contains("haiku") {
        ModelTier::Economy
    } else if m.contains("opus") {
        ModelTier::Premium
    } else {
        // Sonnet, GPT-4o, etc. = Standard
        ModelTier::Standard
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Recommendation {
    pub analyzer: String,
    pub severity: Severity,
    pub title: String,
    pub explanation: String,
    pub estimated_monthly_savings_usd: f64,
    pub action: String,
    pub evidence_session_count: usize,
}
