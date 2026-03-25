use crate::model::{NormalizedSession, Recommendation};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Serialize)]
struct JsonReport<'a> {
    spend: SpendSummary,
    recommendations: &'a [Recommendation],
    sessions_analyzed: usize,
}

#[derive(Serialize)]
struct SpendSummary {
    total_usd: f64,
    daily_average_usd: f64,
    session_count: usize,
    days: u32,
    by_model: Vec<ModelBreakdown>,
    by_project: Vec<ProjectBreakdown>,
}

#[derive(Serialize)]
struct ModelBreakdown {
    model: String,
    cost_usd: f64,
    percentage: f64,
    session_count: usize,
}

#[derive(Serialize)]
struct ProjectBreakdown {
    project: String,
    cost_usd: f64,
    percentage: f64,
    session_count: usize,
}

pub fn render(sessions: &[NormalizedSession], recommendations: &[Recommendation], days: u32) {
    let total: f64 = sessions.iter().map(|s| s.total_cost).sum();
    let daily_average = if days > 0 { total / days as f64 } else { 0.0 };

    // Aggregate by model
    let mut model_map: HashMap<String, (f64, usize)> = HashMap::new();
    for s in sessions {
        let model = s.primary_model().to_string();
        let entry = model_map.entry(model).or_insert((0.0, 0));
        entry.0 += s.total_cost;
        entry.1 += 1;
    }
    let mut by_model: Vec<ModelBreakdown> = model_map
        .into_iter()
        .map(|(model, (cost_usd, session_count))| ModelBreakdown {
            model,
            cost_usd,
            percentage: if total > 0.0 {
                (cost_usd / total) * 100.0
            } else {
                0.0
            },
            session_count,
        })
        .collect();
    by_model.sort_by(|a, b| {
        b.cost_usd
            .partial_cmp(&a.cost_usd)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    // Aggregate by project
    let mut project_map: HashMap<String, (f64, usize)> = HashMap::new();
    for s in sessions {
        let project = s.project.clone().unwrap_or_else(|| "unknown".to_string());
        let entry = project_map.entry(project).or_insert((0.0, 0));
        entry.0 += s.total_cost;
        entry.1 += 1;
    }
    let mut by_project: Vec<ProjectBreakdown> = project_map
        .into_iter()
        .map(|(project, (cost_usd, session_count))| ProjectBreakdown {
            project,
            cost_usd,
            percentage: if total > 0.0 {
                (cost_usd / total) * 100.0
            } else {
                0.0
            },
            session_count,
        })
        .collect();
    by_project.sort_by(|a, b| {
        b.cost_usd
            .partial_cmp(&a.cost_usd)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let report = JsonReport {
        spend: SpendSummary {
            total_usd: total,
            daily_average_usd: daily_average,
            session_count: sessions.len(),
            days,
            by_model,
            by_project,
        },
        recommendations,
        sessions_analyzed: sessions.len(),
    };

    match serde_json::to_string_pretty(&report) {
        Ok(json) => println!("{}", json),
        Err(e) => eprintln!("Error serializing JSON report: {}", e),
    }
}
