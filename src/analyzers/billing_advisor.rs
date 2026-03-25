use crate::config::Config;
use crate::model::{NormalizedSession, Recommendation, Severity};
use crate::pricing::PricingDb;

use super::Analyzer;

pub struct BillingAdvisorAnalyzer;

impl Analyzer for BillingAdvisorAnalyzer {
    fn name(&self) -> &str {
        "billing_advisor"
    }

    fn analyze(
        &self,
        sessions: &[NormalizedSession],
        config: &Config,
        _pricing: &PricingDb,
    ) -> Vec<Recommendation> {
        let total_cost: f64 = sessions.iter().map(|s| s.total_cost).sum();

        // Calculate days spanned by the data
        let days = if sessions.len() >= 2 {
            let earliest = sessions.iter().map(|s| s.start_time).min().unwrap();
            let latest = sessions.iter().map(|s| s.start_time).max().unwrap();
            ((latest - earliest).num_days() as f64).max(1.0)
        } else {
            30.0
        };

        let monthly_spend = total_cost / days * 30.0;
        let ba = &config.analyzers.billing_advisor;

        let mut recs = Vec::new();

        // Check if Pro plan would be cheaper
        if monthly_spend > ba.pro_price && monthly_spend <= ba.pro_api_equivalent {
            recs.push(Recommendation {
                analyzer: self.name().to_string(),
                severity: Severity::Info,
                title: "Consider Anthropic Pro plan".to_string(),
                explanation: format!(
                    "Your estimated monthly API spend is ${:.2}. The Pro plan at ${:.0}/mo \
                     includes usage equivalent to ~${:.0} of API costs.",
                    monthly_spend, ba.pro_price, ba.pro_api_equivalent
                ),
                estimated_monthly_savings_usd: (monthly_spend - ba.pro_price).max(0.0),
                action: "Evaluate switching to the Anthropic Pro subscription plan.".to_string(),
                evidence_session_count: sessions.len(),
            });
        }

        // Check if Max 5x plan would be cheaper
        if monthly_spend > ba.max_5x_price && monthly_spend <= ba.max_5x_api_equivalent {
            recs.push(Recommendation {
                analyzer: self.name().to_string(),
                severity: Severity::Info,
                title: "Consider Anthropic Max (5x) plan".to_string(),
                explanation: format!(
                    "Your estimated monthly API spend is ${:.2}. The Max 5x plan at ${:.0}/mo \
                     includes usage equivalent to ~${:.0} of API costs.",
                    monthly_spend, ba.max_5x_price, ba.max_5x_api_equivalent
                ),
                estimated_monthly_savings_usd: (monthly_spend - ba.max_5x_price).max(0.0),
                action: "Evaluate switching to the Anthropic Max (5x) subscription plan."
                    .to_string(),
                evidence_session_count: sessions.len(),
            });
        }

        // Check if Max 20x plan would be cheaper
        if monthly_spend > ba.max_20x_price && monthly_spend <= ba.max_20x_api_equivalent {
            recs.push(Recommendation {
                analyzer: self.name().to_string(),
                severity: Severity::Warning,
                title: "Consider Anthropic Max (20x) plan".to_string(),
                explanation: format!(
                    "Your estimated monthly API spend is ${:.2}. The Max 20x plan at ${:.0}/mo \
                     includes usage equivalent to ~${:.0} of API costs.",
                    monthly_spend, ba.max_20x_price, ba.max_20x_api_equivalent
                ),
                estimated_monthly_savings_usd: (monthly_spend - ba.max_20x_price).max(0.0),
                action: "Evaluate switching to the Anthropic Max (20x) subscription plan."
                    .to_string(),
                evidence_session_count: sessions.len(),
            });
        }

        recs
    }
}
