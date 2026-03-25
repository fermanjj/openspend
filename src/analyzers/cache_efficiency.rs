use crate::config::Config;
use crate::model::{NormalizedSession, Recommendation, Severity};
use crate::pricing::PricingDb;
use crate::stats;

use super::Analyzer;

pub struct CacheEfficiencyAnalyzer;

impl Analyzer for CacheEfficiencyAnalyzer {
    fn name(&self) -> &str {
        "cache_efficiency"
    }

    fn analyze(
        &self,
        sessions: &[NormalizedSession],
        config: &Config,
        pricing: &PricingDb,
    ) -> Vec<Recommendation> {
        let cfg = &config.analyzers.cache_efficiency;
        let target = cfg.target_hit_rate;
        let breaking_threshold = cfg.cache_breaking_threshold;

        // Only consider sessions with more than 1 turn (caching is irrelevant for single-turn)
        let multi_turn: Vec<&NormalizedSession> =
            sessions.iter().filter(|s| s.turns.len() > 1).collect();

        if multi_turn.is_empty() {
            return vec![];
        }

        // Calculate per-session cache hit rates
        let mut hit_rates: Vec<f64> = Vec::with_capacity(multi_turn.len());
        let mut cache_breaking_count = 0_usize;
        let mut total_input_tokens_all = 0_u64;

        for session in &multi_turn {
            let cache_read: u64 = session.total_cache_read_tokens();
            let cache_write: u64 = session.total_cache_write_tokens();
            let input: u64 = session.total_input_tokens();
            let total = cache_read + cache_write + input;

            if total == 0 {
                continue;
            }

            let rate = cache_read as f64 / total as f64;
            hit_rates.push(rate);
            total_input_tokens_all += total;

            // Check for cache-breaking turns (after index 2)
            let has_breaking_turn = session.turns.iter().any(|t| {
                if t.turn_index <= 2 {
                    return false;
                }
                let turn_total = t.input_tokens + t.cache_read_tokens + t.cache_write_tokens;
                if turn_total == 0 {
                    return false;
                }
                (t.cache_write_tokens as f64 / turn_total as f64) > breaking_threshold
            });

            if has_breaking_turn {
                cache_breaking_count += 1;
            }
        }

        if hit_rates.is_empty() {
            return vec![];
        }

        let actual_median = stats::median(&hit_rates);

        if actual_median >= target {
            // Already meeting target -- no recommendation needed
            return vec![];
        }

        let gap = target - actual_median;

        // Estimate savings: improving cache hit rate reduces input token cost
        // The savings come from paying cache_read price instead of full input price
        // for the additional tokens that would be cache hits.
        let primary_model = most_common_model(sessions);
        let savings_per_token = match pricing.get_pricing(&primary_model) {
            Some(p) => p.input_cost_per_token - p.cache_read_cost_per_token,
            None => return vec![],
        };

        if savings_per_token <= 0.0 {
            return vec![];
        }

        // tokens that could become cache hits = gap * total_input_tokens
        let additional_cache_hits = gap * total_input_tokens_all as f64;
        let raw_savings = additional_cache_hits * savings_per_token;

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
            "Median cache hit rate is {:.0}% across {} multi-turn sessions, \
             below the {:.0}% target.",
            actual_median * 100.0,
            multi_turn.len(),
            target * 100.0
        );

        if cache_breaking_count > 0 {
            explanation.push_str(&format!(
                " {} sessions have cache-breaking turns (large cache_write after turn 2).",
                cache_breaking_count
            ));
        }

        explanation.push_str(&format!(
            " Improving to target could save ~${:.2}/month.",
            monthly_savings
        ));

        vec![Recommendation {
            analyzer: self.name().to_string(),
            severity,
            title: "Low cache hit rate".to_string(),
            explanation,
            estimated_monthly_savings_usd: monthly_savings,
            action: "Reduce prompt churn to improve cache reuse. Avoid large system prompt changes mid-session.".to_string(),
            evidence_session_count: multi_turn.len(),
        }]
    }
}

/// Find the most commonly used model across all sessions.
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

/// Project a raw value to a 30-day window based on session time span.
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
