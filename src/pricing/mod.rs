pub mod aliases;

use crate::config::Config;
use crate::error::{OpenSpendError, Result};
use aliases::{build_alias_map, resolve_model_name};
use serde::Deserialize;
use std::collections::HashMap;

const EMBEDDED_PRICING: &str = include_str!("litellm_data.json");

#[derive(Debug, Deserialize)]
struct LiteLLMEntry {
    input_cost_per_token: Option<f64>,
    output_cost_per_token: Option<f64>,
    cache_read_input_token_cost: Option<f64>,
    cache_creation_input_token_cost: Option<f64>,
    // We ignore all other fields
}

#[derive(Debug, Clone)]
pub struct ModelPricing {
    pub input_cost_per_token: f64,
    pub output_cost_per_token: f64,
    pub cache_read_cost_per_token: f64,
    pub cache_creation_cost_per_token: f64,
}

pub struct PricingDb {
    models: HashMap<String, ModelPricing>,
    alias_map: HashMap<String, String>,
}

impl PricingDb {
    pub fn load() -> Result<Self> {
        let alias_map = build_alias_map();

        // Try user-updated pricing first
        let json_str =
            if let Ok(user_pricing) = std::fs::read_to_string(Config::pricing_cache_path()) {
                user_pricing
            } else {
                EMBEDDED_PRICING.to_string()
            };

        let raw: HashMap<String, serde_json::Value> = serde_json::from_str(&json_str)
            .map_err(|e| OpenSpendError::Pricing(format!("Failed to parse pricing data: {}", e)))?;

        let mut models = HashMap::new();
        for (key, value) in &raw {
            // Skip non-object entries (like the "sample_spec" key)
            if !value.is_object() {
                continue;
            }
            if let Ok(entry) = serde_json::from_value::<LiteLLMEntry>(value.clone()) {
                if let (Some(input), Some(output)) =
                    (entry.input_cost_per_token, entry.output_cost_per_token)
                {
                    models.insert(
                        key.clone(),
                        ModelPricing {
                            input_cost_per_token: input,
                            output_cost_per_token: output,
                            cache_read_cost_per_token: entry
                                .cache_read_input_token_cost
                                .unwrap_or(input * 0.1),
                            cache_creation_cost_per_token: entry
                                .cache_creation_input_token_cost
                                .unwrap_or(input * 1.25),
                        },
                    );
                }
            }
        }

        Ok(PricingDb { models, alias_map })
    }

    /// Look up pricing for a model name, trying aliases and fuzzy matching.
    pub fn get_pricing(&self, model: &str) -> Option<&ModelPricing> {
        // Try direct lookup first
        if let Some(p) = self.models.get(model) {
            return Some(p);
        }

        // Try alias resolution
        let resolved = resolve_model_name(model, &self.alias_map);
        if let Some(p) = self.models.get(&resolved) {
            return Some(p);
        }

        None
    }

    /// Calculate cost for a single turn.
    pub fn calculate_turn_cost(
        &self,
        model: &str,
        input_tokens: u64,
        output_tokens: u64,
        cache_read_tokens: u64,
        cache_write_tokens: u64,
    ) -> f64 {
        let pricing = match self.get_pricing(model) {
            Some(p) => p,
            None => return 0.0, // Unknown model, can't price
        };

        let input_cost = input_tokens as f64 * pricing.input_cost_per_token;
        let output_cost = output_tokens as f64 * pricing.output_cost_per_token;
        let cache_read_cost = cache_read_tokens as f64 * pricing.cache_read_cost_per_token;
        let cache_write_cost = cache_write_tokens as f64 * pricing.cache_creation_cost_per_token;

        input_cost + output_cost + cache_read_cost + cache_write_cost
    }

    /// Get the input cost per token for a model (used by analyzers for counterfactual calculations).
    pub fn get_input_cost_per_token(&self, model: &str) -> Option<f64> {
        self.get_pricing(model).map(|p| p.input_cost_per_token)
    }

    /// Get the model name that the pricing DB actually resolved to.
    #[allow(dead_code)]
    pub fn resolve_model(&self, model: &str) -> String {
        if self.models.contains_key(model) {
            return model.to_string();
        }
        resolve_model_name(model, &self.alias_map)
    }

    /// Check if we have pricing for a model.
    #[allow(dead_code)]
    pub fn has_model(&self, model: &str) -> bool {
        self.get_pricing(model).is_some()
    }

    /// Get the recommended cheaper model for a given model tier.
    /// Premium -> Standard model, Standard -> Economy model.
    pub fn cheaper_alternative(&self, model: &str) -> Option<&str> {
        let m = model.to_lowercase();
        if m.contains("opus") {
            // Recommend the matching Sonnet generation
            if m.contains("4-6") {
                Some("claude-sonnet-4-6")
            } else if m.contains("4-5") || m.contains("4-1") || m.contains("4-2") {
                Some("claude-sonnet-4-5")
            } else {
                Some("claude-sonnet-4-6")
            }
        } else if m.contains("sonnet") {
            Some("claude-haiku-4-5")
        } else if m.contains("gpt-5") || m.contains("gpt-4.1") {
            Some("gpt-4.1-mini")
        } else {
            None
        }
    }
}

/// Fetch latest pricing from LiteLLM GitHub and save to user config dir.
pub fn update_pricing() -> Result<()> {
    let url = "https://raw.githubusercontent.com/BerriAI/litellm/main/model_prices_and_context_window.json";

    eprintln!("Fetching latest pricing from LiteLLM...");

    let response = ureq::get(url)
        .call()
        .map_err(|e| OpenSpendError::Pricing(format!("Failed to fetch pricing: {}", e)))?;

    let body = response
        .into_body()
        .read_to_string()
        .map_err(|e| OpenSpendError::Pricing(format!("Failed to read response: {}", e)))?;

    // Validate it's valid JSON
    let _: serde_json::Value = serde_json::from_str(&body)
        .map_err(|e| OpenSpendError::Pricing(format!("Invalid JSON in response: {}", e)))?;

    let cache_path = Config::pricing_cache_path();
    if let Some(parent) = cache_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&cache_path, &body)?;

    eprintln!("Pricing data saved to {}", cache_path.display());
    Ok(())
}
