use crate::config::Config;
use crate::model::{NormalizedSession, Recommendation, Severity};
use crate::pricing::PricingDb;

use super::Analyzer;

pub struct RetryDetectorAnalyzer;

/// A detected retry sequence within a session.
struct RetrySequence {
    _start_index: usize,
    length: usize,
    waste_cost: f64,
}

impl Analyzer for RetryDetectorAnalyzer {
    fn name(&self) -> &str {
        "retry_detector"
    }

    fn analyze(
        &self,
        sessions: &[NormalizedSession],
        config: &Config,
        _pricing: &PricingDb,
    ) -> Vec<Recommendation> {
        let cfg = &config.analyzers.retry_detector;
        let variance_threshold = cfg.input_variance_threshold;
        let min_seq_len = cfg.min_retry_sequence_length;

        if sessions.is_empty() || min_seq_len < 2 {
            return vec![];
        }

        let mut total_waste = 0.0_f64;
        let mut flagged_session_count = 0_usize;
        let mut total_retry_turns = 0_usize;

        for session in sessions {
            if session.turns.len() < min_seq_len {
                continue;
            }

            let sequences = detect_retry_sequences(session, variance_threshold, min_seq_len);

            if sequences.is_empty() {
                continue;
            }

            flagged_session_count += 1;

            for seq in &sequences {
                total_waste += seq.waste_cost;
                total_retry_turns += seq.length - 1; // first turn is "real", rest are retries
            }
        }

        if flagged_session_count == 0 {
            return vec![];
        }

        let monthly_waste = project_to_monthly(sessions, total_waste);

        if monthly_waste <= 0.0 {
            return vec![];
        }

        let severity = if monthly_waste > 50.0 {
            Severity::Critical
        } else if monthly_waste > 10.0 {
            Severity::Warning
        } else {
            Severity::Info
        };

        vec![Recommendation {
            analyzer: self.name().to_string(),
            severity,
            title: "Retry/spin cycles detected".to_string(),
            explanation: format!(
                "{} sessions contain retry sequences ({} wasted turns). \
                 Estimated wasted spend: ~${:.2}/month.",
                flagged_session_count, total_retry_turns, monthly_waste
            ),
            estimated_monthly_savings_usd: monthly_waste,
            action: "Investigate sessions with repeated similar prompts. \
                     Consider breaking out of retry loops earlier or adjusting prompts."
                .to_string(),
            evidence_session_count: flagged_session_count,
        }]
    }
}

/// Total context size for a turn (input + cache_read + cache_write).
/// This is the real measure of context size; raw input_tokens is usually tiny
/// because most input is cache hits.
fn turn_total_context(turn: &crate::model::NormalizedTurn) -> u64 {
    turn.input_tokens + turn.cache_read_tokens + turn.cache_write_tokens
}

/// Detect retry sequences within a session using a sliding window approach.
///
/// Consecutive turns whose total context size (input + cache) are within
/// `variance_threshold` of each other are considered retries. We also require
/// that output_tokens are similar (within 50%), since a real retry produces
/// similar output length.
fn detect_retry_sequences(
    session: &NormalizedSession,
    variance_threshold: f64,
    min_seq_len: usize,
) -> Vec<RetrySequence> {
    let turns = &session.turns;
    if turns.len() < min_seq_len {
        return vec![];
    }

    let mut sequences = Vec::new();
    let mut seq_start = 0_usize;

    while seq_start < turns.len() {
        let base_context = turn_total_context(&turns[seq_start]) as f64;
        let base_output = turns[seq_start].output_tokens as f64;

        // Only consider turns with meaningful output (> 100 tokens).
        // Turns with tiny output (< 100 tokens) are often streaming fragments,
        // tool acknowledgments, or subagent scaffolding — not real work.
        if base_context < 5000.0 || base_output < 100.0 {
            seq_start += 1;
            continue;
        }

        let mut seq_end = seq_start + 1;

        while seq_end < turns.len() {
            let current_context = turn_total_context(&turns[seq_end]) as f64;
            let current_output = turns[seq_end].output_tokens as f64;

            // Candidate must also have meaningful output
            if current_context < 5000.0 || current_output < 100.0 {
                break;
            }

            // Very tight context similarity: a real retry resends nearly
            // identical context (< 1% change)
            let prev_context = turn_total_context(&turns[seq_end - 1]) as f64;
            let context_diff = (current_context - prev_context).abs() / prev_context;

            // Output should also be similar (within 50%)
            let prev_output = turns[seq_end - 1].output_tokens as f64;
            let output_diff = (current_output - prev_output).abs() / prev_output;

            if context_diff <= variance_threshold && output_diff <= 0.50 {
                seq_end += 1;
            } else {
                break;
            }
        }

        let length = seq_end - seq_start;
        if length >= min_seq_len {
            // Waste = cost of all turns except the first in the sequence
            let waste_cost: f64 = turns[seq_start + 1..seq_end]
                .iter()
                .map(|t| t.cost_usd)
                .sum();

            sequences.push(RetrySequence {
                _start_index: seq_start,
                length,
                waste_cost,
            });

            // Move past this sequence
            seq_start = seq_end;
        } else {
            seq_start += 1;
        }
    }

    sequences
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
