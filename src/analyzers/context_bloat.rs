use crate::config::Config;
use crate::model::{NormalizedSession, Recommendation, Severity};
use crate::pricing::PricingDb;
use crate::stats;

use super::Analyzer;

pub struct ContextBloatAnalyzer;

impl Analyzer for ContextBloatAnalyzer {
    fn name(&self) -> &str {
        "context_bloat"
    }

    fn analyze(
        &self,
        sessions: &[NormalizedSession],
        config: &Config,
        pricing: &PricingDb,
    ) -> Vec<Recommendation> {
        let cfg = &config.analyzers.context_bloat;

        // Only consider sessions that have turns
        let sessions_with_turns: Vec<&NormalizedSession> =
            sessions.iter().filter(|s| !s.turns.is_empty()).collect();

        if sessions_with_turns.is_empty() {
            return vec![];
        }

        // Step 1: Calculate initial context for each session
        let initial_contexts: Vec<f64> = sessions_with_turns
            .iter()
            .map(|s| {
                let first = &s.turns[0];
                (first.input_tokens + first.cache_write_tokens + first.cache_read_tokens) as f64
            })
            .collect();

        let median_initial = stats::median(&initial_contexts);

        if median_initial <= 0.0 {
            return vec![];
        }

        // Step 2: Flag sessions with initial context > bloat_multiplier * median
        let bloat_threshold = median_initial * cfg.bloat_multiplier;

        let mut flagged_sessions: Vec<(&NormalizedSession, f64)> = Vec::new();
        for (i, session) in sessions_with_turns.iter().enumerate() {
            if initial_contexts[i] > bloat_threshold {
                flagged_sessions.push((session, initial_contexts[i]));
            }
        }

        if flagged_sessions.is_empty() {
            return vec![];
        }

        // Step 3: Group flagged sessions by project, find worst project
        let mut project_counts: std::collections::HashMap<&str, (usize, f64)> =
            std::collections::HashMap::new();
        for (session, initial_ctx) in &flagged_sessions {
            let project = session.project.as_deref().unwrap_or("(no project)");
            let entry = project_counts.entry(project).or_insert((0, 0.0));
            entry.0 += 1;
            entry.1 += initial_ctx;
        }

        let worst_project = project_counts
            .iter()
            .max_by(|a, b| {
                a.1 .1
                    .partial_cmp(&b.1 .1)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(name, _)| *name)
            .unwrap_or("(unknown)");

        // Step 4: Calculate growth rate per session
        let mut growth_rates: Vec<f64> = Vec::new();
        for session in &sessions_with_turns {
            if session.turns.len() < 2 {
                continue;
            }
            let first_input = session.turns[0].input_tokens as f64;
            let last_input = session.turns.last().unwrap().input_tokens as f64;
            let num_turns = session.turns.len() as f64;
            if first_input > 0.0 {
                let rate = (last_input - first_input) / num_turns;
                growth_rates.push(rate);
            }
        }

        let avg_growth = if growth_rates.is_empty() {
            0.0
        } else {
            stats::mean(&growth_rates)
        };

        // Step 5: Estimate savings
        // Excess tokens per flagged session = initial_context - median_initial
        let excess_tokens: f64 = flagged_sessions
            .iter()
            .map(|(_, ctx)| ctx - median_initial)
            .sum();

        // Use the most common model's pricing for estimation
        let primary_model = most_common_model(sessions);
        let cost_per_token = pricing
            .get_input_cost_per_token(&primary_model)
            .unwrap_or(0.0);

        let raw_savings = excess_tokens * cost_per_token;
        let monthly_savings = project_to_monthly(sessions, raw_savings);

        if monthly_savings <= 0.0 {
            return vec![];
        }

        let severity = if monthly_savings > 50.0 {
            Severity::Critical
        } else if monthly_savings > 10.0 {
            Severity::Warning
        } else {
            Severity::Info
        };

        let mut explanation = format!(
            "{} of {} sessions have bloated initial context (>{:.0} tokens vs {:.0} median). \
             Worst project: \"{}\".",
            flagged_sessions.len(),
            sessions_with_turns.len(),
            bloat_threshold,
            median_initial,
            worst_project,
        );

        if avg_growth > 0.0 {
            explanation.push_str(&format!(
                " Average context growth: {:.0} tokens/turn.",
                avg_growth
            ));
        }

        explanation.push_str(&format!(
            " Reducing initial context could save ~${:.2}/month.",
            monthly_savings
        ));

        vec![Recommendation {
            analyzer: self.name().to_string(),
            severity,
            title: "Excessive initial context in sessions".to_string(),
            explanation,
            estimated_monthly_savings_usd: monthly_savings,
            action: "Trim large system prompts and reduce files loaded at session start. \
                     Consider lazy-loading context as needed."
                .to_string(),
            evidence_session_count: flagged_sessions.len(),
        }]
    }
}

fn most_common_model(sessions: &[NormalizedSession]) -> String {
    let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for session in sessions {
        for turn in &session.turns {
            *counts.entry(turn.model.as_str()).or_default() += 1;
        }
    }
    counts
        .into_iter()
        .max_by_key(|(_, c)| *c)
        .map(|(m, _)| m.to_string())
        .unwrap_or_default()
}

fn project_to_monthly(sessions: &[NormalizedSession], raw: f64) -> f64 {
    if sessions.is_empty() {
        return 0.0;
    }
    let earliest = sessions.iter().map(|s| s.start_time).min().unwrap();
    let latest = sessions.iter().map(|s| s.end_time).max().unwrap();
    let window_days = (latest - earliest).num_seconds() as f64 / 86400.0;

    if window_days < 1.0 {
        raw * 30.0
    } else {
        raw / window_days * 30.0
    }
}
