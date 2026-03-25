use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Deserialize, Default)]
pub struct Config {
    #[serde(default)]
    pub analysis: AnalysisConfig,
    #[serde(default)]
    pub analyzers: AnalyzersConfig,
}

#[derive(Debug, Deserialize)]
pub struct AnalysisConfig {
    #[serde(default = "default_days")]
    pub default_days: u32,
}

impl Default for AnalysisConfig {
    fn default() -> Self {
        Self {
            default_days: default_days(),
        }
    }
}

fn default_days() -> u32 {
    30
}

#[derive(Debug, Deserialize, Default)]
pub struct AnalyzersConfig {
    #[serde(default)]
    pub model_mismatch: ModelMismatchConfig,
    #[serde(default)]
    pub cache_efficiency: CacheEfficiencyConfig,
    #[serde(default)]
    pub context_bloat: ContextBloatConfig,
    #[serde(default)]
    pub retry_detector: RetryDetectorConfig,
    #[serde(default)]
    pub cost_spike: CostSpikeConfig,
    #[serde(default)]
    pub billing_advisor: BillingAdvisorConfig,
    #[serde(default)]
    pub cost_forecast: CostForecastConfig,
}

#[derive(Debug, Deserialize)]
pub struct ModelMismatchConfig {
    #[serde(default = "default_500")]
    pub simple_max_avg_output_tokens: u64,
    #[serde(default = "default_3")]
    pub simple_max_turns: usize,
    #[serde(default = "default_5")]
    pub simple_max_duration_minutes: f64,
    #[serde(default = "default_1500")]
    pub moderate_max_avg_output_tokens: u64,
    #[serde(default = "default_8")]
    pub moderate_max_turns: usize,
    #[serde(default = "default_20")]
    pub moderate_max_duration_minutes: f64,
}

impl Default for ModelMismatchConfig {
    fn default() -> Self {
        Self {
            simple_max_avg_output_tokens: 500,
            simple_max_turns: 3,
            simple_max_duration_minutes: 5.0,
            moderate_max_avg_output_tokens: 1500,
            moderate_max_turns: 8,
            moderate_max_duration_minutes: 20.0,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct CacheEfficiencyConfig {
    #[serde(default = "default_0_70")]
    pub target_hit_rate: f64,
    #[serde(default = "default_0_20")]
    pub cache_breaking_threshold: f64,
}

impl Default for CacheEfficiencyConfig {
    fn default() -> Self {
        Self {
            target_hit_rate: 0.70,
            cache_breaking_threshold: 0.20,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct ContextBloatConfig {
    #[serde(default = "default_1_5")]
    pub bloat_multiplier: f64,
    #[serde(default = "default_2_0")]
    pub growth_rate_multiplier: f64,
}

impl Default for ContextBloatConfig {
    fn default() -> Self {
        Self {
            bloat_multiplier: 1.5,
            growth_rate_multiplier: 2.0,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct RetryDetectorConfig {
    #[serde(default = "default_0_15")]
    pub input_variance_threshold: f64,
    #[serde(default = "default_3")]
    pub min_retry_sequence_length: usize,
}

impl Default for RetryDetectorConfig {
    fn default() -> Self {
        Self {
            input_variance_threshold: 0.15,
            min_retry_sequence_length: 3,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct CostSpikeConfig {
    #[serde(default = "default_1_5")]
    pub tukey_multiplier: f64,
}

impl Default for CostSpikeConfig {
    fn default() -> Self {
        Self {
            tukey_multiplier: 1.5,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct BillingAdvisorConfig {
    #[serde(default = "default_20")]
    pub pro_price: f64,
    #[serde(default = "default_150")]
    pub pro_api_equivalent: f64,
    #[serde(default = "default_100")]
    pub max_5x_price: f64,
    #[serde(default = "default_750")]
    pub max_5x_api_equivalent: f64,
    #[serde(default = "default_200")]
    pub max_20x_price: f64,
    #[serde(default = "default_3000")]
    pub max_20x_api_equivalent: f64,
}

impl Default for BillingAdvisorConfig {
    fn default() -> Self {
        Self {
            pro_price: 20.0,
            pro_api_equivalent: 150.0,
            max_5x_price: 100.0,
            max_5x_api_equivalent: 750.0,
            max_20x_price: 200.0,
            max_20x_api_equivalent: 3000.0,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct CostForecastConfig {
    #[serde(default = "default_7")]
    pub ewma_half_life_days: f64,
}

impl Default for CostForecastConfig {
    fn default() -> Self {
        Self {
            ewma_half_life_days: 7.0,
        }
    }
}

// Default value functions for serde
fn default_500() -> u64 {
    500
}
fn default_1500() -> u64 {
    1500
}
fn default_3() -> usize {
    3
}
fn default_5() -> f64 {
    5.0
}
fn default_7() -> f64 {
    7.0
}
fn default_8() -> usize {
    8
}
fn default_20() -> f64 {
    20.0
}
fn default_100() -> f64 {
    100.0
}
fn default_150() -> f64 {
    150.0
}
fn default_200() -> f64 {
    200.0
}
fn default_750() -> f64 {
    750.0
}
fn default_3000() -> f64 {
    3000.0
}
fn default_0_15() -> f64 {
    0.15
}
fn default_0_20() -> f64 {
    0.20
}
fn default_0_70() -> f64 {
    0.70
}
fn default_1_5() -> f64 {
    1.5
}
fn default_2_0() -> f64 {
    2.0
}

impl Config {
    pub fn load() -> Self {
        let path = config_path();
        if path.exists() {
            match std::fs::read_to_string(&path) {
                Ok(contents) => match toml::from_str(&contents) {
                    Ok(config) => return config,
                    Err(e) => {
                        eprintln!(
                            "Warning: Failed to parse config at {}: {}",
                            path.display(),
                            e
                        );
                    }
                },
                Err(e) => {
                    eprintln!(
                        "Warning: Failed to read config at {}: {}",
                        path.display(),
                        e
                    );
                }
            }
        }
        Config::default()
    }

    pub fn config_dir() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("~/.config"))
            .join("openspend")
    }

    pub fn pricing_cache_path() -> PathBuf {
        Self::config_dir().join("pricing.json")
    }
}

pub fn config_path() -> PathBuf {
    Config::config_dir().join("config.toml")
}
