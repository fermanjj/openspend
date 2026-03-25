pub mod billing_advisor;
pub mod cache_efficiency;
pub mod context_bloat;
pub mod cost_forecast;
pub mod cost_spike;
pub mod model_mismatch;
pub mod retry_detector;

use crate::config::Config;
use crate::model::{NormalizedSession, Recommendation};
use crate::pricing::PricingDb;

pub trait Analyzer {
    fn name(&self) -> &str;
    fn analyze(
        &self,
        sessions: &[NormalizedSession],
        config: &Config,
        pricing: &PricingDb,
    ) -> Vec<Recommendation>;
}

/// Run all analyzers and return recommendations sorted by savings (descending).
pub fn run_all(
    sessions: &[NormalizedSession],
    config: &Config,
    pricing: &PricingDb,
) -> Vec<Recommendation> {
    let analyzers: Vec<Box<dyn Analyzer>> = vec![
        Box::new(model_mismatch::ModelMismatchAnalyzer),
        Box::new(cache_efficiency::CacheEfficiencyAnalyzer),
        Box::new(context_bloat::ContextBloatAnalyzer),
        Box::new(retry_detector::RetryDetectorAnalyzer),
        Box::new(cost_spike::CostSpikeAnalyzer),
        Box::new(billing_advisor::BillingAdvisorAnalyzer),
        Box::new(cost_forecast::CostForecastAnalyzer),
    ];

    let mut recommendations: Vec<Recommendation> = analyzers
        .iter()
        .flat_map(|a| a.analyze(sessions, config, pricing))
        .collect();

    recommendations.sort_by(|a, b| {
        b.estimated_monthly_savings_usd
            .partial_cmp(&a.estimated_monthly_savings_usd)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    recommendations
}
