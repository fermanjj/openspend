use crate::config::Config;
use crate::model::{
    model_tier, Complexity, ModelTier, NormalizedSession, Recommendation, Severity,
};
use crate::pricing::PricingDb;

use super::Analyzer;

pub struct ModelMismatchAnalyzer;

impl Analyzer for ModelMismatchAnalyzer {
    fn name(&self) -> &str {
        "model_mismatch"
    }

    fn analyze(
        &self,
        sessions: &[NormalizedSession],
        config: &Config,
        pricing: &PricingDb,
    ) -> Vec<Recommendation> {
        if sessions.is_empty() {
            return vec![];
        }

        let cfg = &config.analyzers.model_mismatch;

        let mut total_actual_cost = 0.0_f64;
        let mut total_counterfactual_cost = 0.0_f64;
        let mut flagged_count = 0_usize;

        for session in sessions {
            if session.turns.is_empty() {
                continue;
            }

            let complexity = classify_complexity(session, cfg);
            let model = session.primary_model();
            let tier = model_tier(model);

            if !is_mismatch(tier, complexity) {
                continue;
            }

            flagged_count += 1;
            total_actual_cost += session.total_cost;

            // Calculate counterfactual cost using cheaper alternative
            let cheaper = pricing.cheaper_alternative(model);
            if let Some(alt_model) = cheaper {
                let counterfactual: f64 = session
                    .turns
                    .iter()
                    .map(|t| {
                        pricing.calculate_turn_cost(
                            alt_model,
                            t.input_tokens,
                            t.output_tokens,
                            t.cache_read_tokens,
                            t.cache_write_tokens,
                        )
                    })
                    .sum();
                total_counterfactual_cost += counterfactual;
            } else {
                // No cheaper alternative known; assume no savings
                total_counterfactual_cost += session.total_cost;
            }
        }

        if flagged_count == 0 {
            return vec![];
        }

        let raw_savings = total_actual_cost - total_counterfactual_cost;
        if raw_savings <= 0.0 {
            return vec![];
        }

        // Project savings to 30 days based on the analysis window
        let monthly_savings = project_to_monthly(sessions, raw_savings);

        let severity = if monthly_savings > 50.0 {
            Severity::Critical
        } else if monthly_savings > 10.0 {
            Severity::Warning
        } else {
            Severity::Info
        };

        vec![Recommendation {
            analyzer: self.name().to_string(),
            severity,
            title: "Premium models used for simple tasks".to_string(),
            explanation: format!(
                "{} sessions used high-tier models for low-complexity tasks. \
                 Switching to cheaper models for these sessions could save ~${:.2}/month.",
                flagged_count, monthly_savings
            ),
            estimated_monthly_savings_usd: monthly_savings,
            action: "Use economy or standard-tier models for simple, short sessions.".to_string(),
            evidence_session_count: flagged_count,
        }]
    }
}

/// Classify session complexity by taking the HIGHEST (most conservative) rating
/// across output tokens, turn count, and duration.
fn classify_complexity(
    session: &NormalizedSession,
    cfg: &crate::config::ModelMismatchConfig,
) -> Complexity {
    let avg_output = session.avg_output_tokens_per_turn();
    let turn_count = session.turns.len();
    let duration = session.duration_minutes();

    let by_output = if avg_output < cfg.simple_max_avg_output_tokens as f64 {
        Complexity::Simple
    } else if avg_output < cfg.moderate_max_avg_output_tokens as f64 {
        Complexity::Moderate
    } else {
        Complexity::Complex
    };

    let by_turns = if turn_count <= cfg.simple_max_turns {
        Complexity::Simple
    } else if turn_count <= cfg.moderate_max_turns {
        Complexity::Moderate
    } else {
        Complexity::Complex
    };

    let by_duration = if duration < cfg.simple_max_duration_minutes {
        Complexity::Simple
    } else if duration < cfg.moderate_max_duration_minutes {
        Complexity::Moderate
    } else {
        Complexity::Complex
    };

    // Take the highest complexity (most conservative)
    *[by_output, by_turns, by_duration]
        .iter()
        .max()
        .unwrap_or(&Complexity::Complex)
}

/// Returns true if the model tier exceeds the task complexity.
fn is_mismatch(tier: ModelTier, complexity: Complexity) -> bool {
    matches!(
        (tier, complexity),
        (ModelTier::Premium, Complexity::Simple)
            | (ModelTier::Premium, Complexity::Moderate)
            | (ModelTier::Standard, Complexity::Simple)
    )
}

/// Project a raw savings value to a 30-day window based on the span of sessions.
fn project_to_monthly(sessions: &[NormalizedSession], raw_savings: f64) -> f64 {
    if sessions.is_empty() {
        return 0.0;
    }

    let earliest = sessions.iter().map(|s| s.start_time).min().unwrap();
    let latest = sessions.iter().map(|s| s.end_time).max().unwrap();
    let window_days = (latest - earliest).num_seconds() as f64 / 86400.0;

    if window_days < 1.0 {
        // Less than a day of data; assume it represents one day
        raw_savings * 30.0
    } else {
        raw_savings / window_days * 30.0
    }
}
