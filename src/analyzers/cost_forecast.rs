use crate::config::Config;
use crate::model::{NormalizedSession, Recommendation, Severity};
use crate::pricing::PricingDb;
use crate::stats;
use std::collections::BTreeMap;

use super::Analyzer;

pub struct CostForecastAnalyzer;

impl Analyzer for CostForecastAnalyzer {
    fn name(&self) -> &str {
        "cost_forecast"
    }

    fn analyze(
        &self,
        sessions: &[NormalizedSession],
        config: &Config,
        _pricing: &PricingDb,
    ) -> Vec<Recommendation> {
        if sessions.is_empty() {
            return Vec::new();
        }

        // Aggregate daily costs
        let mut daily_costs: BTreeMap<String, f64> = BTreeMap::new();
        for s in sessions {
            let day = s.start_time.format("%Y-%m-%d").to_string();
            *daily_costs.entry(day).or_default() += s.total_cost;
        }

        if daily_costs.len() < 3 {
            return Vec::new();
        }

        let costs: Vec<f64> = daily_costs.values().copied().collect();
        let half_life = config.analyzers.cost_forecast.ewma_half_life_days;
        let trend = stats::ewma(&costs, half_life);
        let avg = stats::mean(&costs);
        let sd = stats::stddev(&costs);

        let projected_monthly = trend * 30.0;
        let low = (trend - 1.96 * sd).max(0.0) * 30.0;
        let high = (trend + 1.96 * sd) * 30.0;

        let trend_dir = if trend > avg * 1.15 {
            "increasing"
        } else if trend < avg * 0.85 {
            "decreasing"
        } else {
            "stable"
        };

        let change_pct = if avg > 0.0 {
            ((trend - avg) / avg) * 100.0
        } else {
            0.0
        };

        // Always report forecast — it's useful context
        let (severity, savings) = if trend > avg * 1.25 && avg > 0.5 {
            let increase = projected_monthly - avg * 30.0;
            (Severity::Warning, increase)
        } else {
            (Severity::Info, 0.0)
        };

        vec![Recommendation {
            analyzer: self.name().to_string(),
            severity,
            title: format!(
                "Forecast: ${:.0}-${:.0}/mo ({} trend)",
                low, high, trend_dir
            ),
            explanation: format!(
                "Next month projected spend: ${:.2} (95% CI: ${:.0}-${:.0}). \
                 Daily trend ${:.2} vs average ${:.2} ({:+.0}%).",
                projected_monthly, low, high, trend, avg, change_pct
            ),
            estimated_monthly_savings_usd: savings,
            action: if trend_dir == "increasing" {
                "Review recent sessions to identify the cause of increased spending.".to_string()
            } else {
                "No action needed.".to_string()
            },
            evidence_session_count: sessions.len(),
        }]
    }
}
