use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "openspend",
    about = "Cost intelligence for AI coding agents",
    version
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Analyze spending patterns and get optimization recommendations
    Analyze {
        /// Number of days to analyze
        #[arg(long, default_value = "30")]
        days: u32,
        /// Filter by project name
        #[arg(long)]
        project: Option<String>,
        /// Filter by provider name (e.g. "claude", "codex")
        #[arg(long)]
        provider: Option<String>,
        /// Output as JSON instead of terminal report
        #[arg(long)]
        json: bool,
        /// Disable colored output
        #[arg(long)]
        no_color: bool,
        /// Print raw session data for debugging
        #[arg(long)]
        debug: bool,
    },
    /// List sessions with cost data
    Sessions {
        /// Number of days to include
        #[arg(long, default_value = "30")]
        days: u32,
        /// Sort field: date, cost, tokens, turns
        #[arg(long, default_value = "date")]
        sort: String,
        /// Maximum number of sessions to display
        #[arg(long, default_value = "20")]
        limit: usize,
    },
    /// Fetch latest model pricing from LiteLLM
    UpdatePricing,
    /// Show current configuration and paths
    Config,
}
