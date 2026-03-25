mod analyzers;
mod cli;
mod config;
mod error;
mod model;
mod output;
mod pricing;
mod providers;
mod stats;

use chrono::{Duration, Utc};
use clap::Parser;
use num_format::{Locale, ToFormattedString};

use crate::cli::{Cli, Commands};
use crate::config::Config;
use crate::model::NormalizedSession;
use crate::pricing::PricingDb;

fn main() {
    let cli = Cli::parse();

    let result = match cli.command {
        Some(Commands::UpdatePricing) => handle_update_pricing(),
        Some(Commands::Config) => handle_config(),
        Some(Commands::Sessions { days, sort, limit }) => handle_sessions(days, sort, limit),
        Some(Commands::Analyze {
            days,
            project,
            provider,
            json,
            no_color,
            debug,
        }) => handle_analyze(days, project, provider, json, no_color, debug),
        None => handle_analyze(30, None, None, false, false, false),
    };

    if let Err(e) = result {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}

fn handle_update_pricing() -> error::Result<()> {
    pricing::update_pricing()?;
    println!("Pricing data updated successfully.");
    Ok(())
}

fn handle_config() -> error::Result<()> {
    let config = Config::load();
    let config_dir = Config::config_dir();
    let config_path = config::config_path();
    let pricing_path = Config::pricing_cache_path();

    println!("openspend configuration");
    println!();
    println!("  Config directory:  {}", config_dir.display());
    println!("  Config file:       {}", config_path.display());
    println!(
        "                     {}",
        if config_path.exists() {
            "found"
        } else {
            "not found (using defaults)"
        }
    );
    println!("  Pricing cache:     {}", pricing_path.display());
    println!(
        "                     {}",
        if pricing_path.exists() {
            "found"
        } else {
            "not found (using embedded)"
        }
    );
    println!();
    println!("  Analysis defaults:");
    println!("    Default days:    {}", config.analysis.default_days);
    println!();
    println!("  Analyzer thresholds:");
    println!(
        "    Model mismatch:  simple_max_turns={}  simple_max_avg_output_tokens={}",
        config.analyzers.model_mismatch.simple_max_turns,
        config.analyzers.model_mismatch.simple_max_avg_output_tokens
    );
    println!(
        "    Cache efficiency: target_hit_rate={:.0}%  cache_breaking_threshold={:.0}%",
        config.analyzers.cache_efficiency.target_hit_rate * 100.0,
        config.analyzers.cache_efficiency.cache_breaking_threshold * 100.0
    );
    println!(
        "    Context bloat:   bloat_multiplier={:.1}x  growth_rate_multiplier={:.1}x",
        config.analyzers.context_bloat.bloat_multiplier,
        config.analyzers.context_bloat.growth_rate_multiplier
    );
    println!(
        "    Cost spike:      tukey_multiplier={:.1}",
        config.analyzers.cost_spike.tukey_multiplier
    );

    Ok(())
}

fn handle_sessions(days: u32, sort: String, limit: usize) -> error::Result<()> {
    let pricing = PricingDb::load()?;
    let all_sessions = providers::load_all_sessions(&pricing)?;
    let cutoff = Utc::now() - Duration::days(days as i64);
    let mut sessions: Vec<&NormalizedSession> = all_sessions
        .iter()
        .filter(|s| s.start_time >= cutoff)
        .collect();

    // Sort
    match sort.as_str() {
        "cost" => sessions.sort_by(|a, b| {
            b.total_cost
                .partial_cmp(&a.total_cost)
                .unwrap_or(std::cmp::Ordering::Equal)
        }),
        "tokens" => sessions.sort_by_key(|s| std::cmp::Reverse(s.total_tokens())),
        "turns" => sessions.sort_by_key(|s| std::cmp::Reverse(s.turns.len())),
        _ => {
            // "date" or any unrecognized sort field - sort by date descending
            sessions.sort_by(|a, b| b.start_time.cmp(&a.start_time));
        }
    }

    sessions.truncate(limit);

    // Print header
    println!(
        "{:<12} {:<24} {:<24} {:>6} {:>12} {:>10}",
        "DATE", "PROJECT", "MODEL", "TURNS", "TOKENS", "COST"
    );
    println!("{}", "-".repeat(92));

    for s in &sessions {
        let date = s.start_time.format("%Y-%m-%d").to_string();
        let project = s.project.as_deref().unwrap_or("unknown");
        let project_display = if project.len() > 22 {
            format!("{}...", &project[..19])
        } else {
            project.to_string()
        };
        let model = s.primary_model();
        let model_display = if model.len() > 22 {
            format!("{}...", &model[..19])
        } else {
            model.to_string()
        };
        let total_tokens = s.total_tokens();
        let tokens_str = total_tokens.to_formatted_string(&Locale::en);

        println!(
            "{:<12} {:<24} {:<24} {:>6} {:>12} {:>10}",
            date,
            project_display,
            model_display,
            s.turns.len(),
            tokens_str,
            format!("${:.2}", s.total_cost)
        );
    }

    println!("{}", "-".repeat(92));
    let shown = sessions.len();
    let total_all = all_sessions
        .iter()
        .filter(|s| s.start_time >= cutoff)
        .count();
    if shown < total_all {
        println!(
            "Showing {} of {} sessions (use --limit to see more)",
            shown, total_all
        );
    } else {
        println!("{} sessions in the last {} days", shown, days);
    }

    Ok(())
}

fn handle_analyze(
    days: u32,
    project: Option<String>,
    provider: Option<String>,
    json: bool,
    no_color: bool,
    debug: bool,
) -> error::Result<()> {
    if no_color {
        colored::control::set_override(false);
    }

    let config = Config::load();
    let pricing = PricingDb::load()?;
    let all_sessions = providers::load_all_sessions(&pricing)?;

    // Filter by days
    let cutoff = Utc::now() - Duration::days(days as i64);
    let mut sessions: Vec<NormalizedSession> = all_sessions
        .into_iter()
        .filter(|s| s.start_time >= cutoff)
        .collect();

    // Filter by project
    if let Some(ref proj_filter) = project {
        let filter_lower = proj_filter.to_lowercase();
        sessions.retain(|s| {
            s.project
                .as_ref()
                .map(|p| p.to_lowercase().contains(&filter_lower))
                .unwrap_or(false)
        });
    }

    // Filter by provider
    if let Some(ref prov_filter) = provider {
        let filter_lower = prov_filter.to_lowercase();
        sessions.retain(|s| {
            let provider_name = s.provider.to_string().to_lowercase();
            provider_name.contains(&filter_lower)
        });
    }

    if sessions.is_empty() {
        let mut msg = format!("No sessions found in the last {} days", days);
        if let Some(ref p) = project {
            msg.push_str(&format!(" for project \"{}\"", p));
        }
        if let Some(ref p) = provider {
            msg.push_str(&format!(" with provider \"{}\"", p));
        }
        msg.push('.');
        eprintln!("{}", msg);
        return Ok(());
    }

    if debug {
        eprintln!("--- DEBUG: Raw Session Data ---");
        for s in &sessions {
            eprintln!(
                "  id={} provider={} project={} model={} turns={} tokens={} cost=${:.4} start={} end={}",
                s.id,
                s.provider,
                s.project.as_deref().unwrap_or("none"),
                s.primary_model(),
                s.turns.len(),
                s.total_tokens(),
                s.total_cost,
                s.start_time,
                s.end_time
            );
        }
        eprintln!("--- END DEBUG ({} sessions) ---", sessions.len());
        eprintln!();
    }

    let recommendations = analyzers::run_all(&sessions, &config, &pricing);

    if json {
        output::json::render(&sessions, &recommendations, days);
    } else {
        output::terminal::render(&sessions, &recommendations, days);
    }

    Ok(())
}
