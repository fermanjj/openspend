use crate::config::Config;
use crate::model::{NormalizedSession, Recommendation, Severity};
use crate::pricing::PricingDb;
use crate::stats;

use super::Analyzer;

pub struct CostSpikeAnalyzer;

impl Analyzer for CostSpikeAnalyzer {
    fn name(&self) -> &str {
        "cost_spike"
    }

    fn analyze(
        &self,
        sessions: &[NormalizedSession],
        config: &Config,
        _pricing: &PricingDb,
    ) -> Vec<Recommendation> {
        if sessions.len() < 4 {
            // Need enough data points for meaningful IQR calculation
            return vec![];
        }

        let cfg = &config.analyzers.cost_spike;
        let tukey_k = cfg.tukey_multiplier;

        let costs: Vec<f64> = sessions.iter().map(|s| s.total_cost).collect();

        let q1 = stats::percentile(&costs, 0.25);
        let q3 = stats::percentile(&costs, 0.75);
        let iqr = q3 - q1;

        // If IQR is essentially zero, all sessions cost about the same -- no spikes
        if iqr < 1e-9 {
            return vec![];
        }

        let spike_threshold = q3 + tukey_k * iqr;

        let mut spike_count = 0_usize;
        let mut spike_total_cost = 0.0_f64;
        let total_cost: f64 = costs.iter().sum();

        for &cost in &costs {
            if cost > spike_threshold {
                spike_count += 1;
                spike_total_cost += cost;
            }
        }

        if spike_count == 0 {
            return vec![];
        }

        let spike_pct = if total_cost > 0.0 {
            spike_total_cost / total_cost * 100.0
        } else {
            0.0
        };

        // Estimate monthly savings as the excess above the threshold for spike sessions
        let raw_excess: f64 = costs
            .iter()
            .filter(|&&c| c > spike_threshold)
            .map(|&c| c - spike_threshold)
            .sum();

        let monthly_savings = project_to_monthly(sessions, raw_excess);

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
            title: "Cost spikes detected".to_string(),
            explanation: format!(
                "{} of {} sessions are statistical cost outliers (>${:.2} per session). \
                 These {} spike sessions account for ${:.2} ({:.1}% of total spend).",
                spike_count,
                sessions.len(),
                spike_threshold,
                spike_count,
                spike_total_cost,
                spike_pct,
            ),
            estimated_monthly_savings_usd: monthly_savings,
            action: "Investigate high-cost sessions for runaway loops or oversized context. \
                     Consider setting per-session cost limits."
                .to_string(),
            evidence_session_count: spike_count,
        }]
    }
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
