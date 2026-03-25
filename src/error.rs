use thiserror::Error;

#[derive(Error, Debug)]
#[allow(dead_code)]
pub enum OpenSpendError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Config error: {0}")]
    Config(String),

    #[error("Provider error: {0}")]
    Provider(String),

    #[error("Pricing error: {0}")]
    Pricing(String),

    #[error("No session data found. Checked:\n  - ~/.claude/projects/\n  - ~/.codex/sessions/\n\nMake sure you've used Claude Code or Codex CLI at least once.")]
    NoData,

    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, OpenSpendError>;
