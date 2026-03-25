use crate::model::{NormalizedSession, Recommendation, Severity};
use colored::Colorize;
use std::collections::HashMap;

pub fn render(sessions: &[NormalizedSession], recommendations: &[Recommendation], days: u32) {
    let total: f64 = sessions.iter().map(|s| s.total_cost).sum();
    let daily_average = if days > 0 { total / days as f64 } else { 0.0 };

    // Header
    println!();
    println!(
        "{}",
        "============================================================".bold()
    );
    println!(
        "{}",
        "  openspend  |  Cost Intelligence for AI Coding Agents".bold()
    );
    println!(
        "{}",
        "============================================================".bold()
    );
    println!();

    // --- YOUR SPEND ---
    println!(
        "{}",
        format!("--- YOUR SPEND (Last {} Days) ---", days).bold()
    );
    println!();
    println!(
        "  Total: {} across {} sessions",
        format!("${:.2}", total).bold().green(),
        sessions.len()
    );
    println!(
        "  Daily average: {}",
        format!("${:.2}", daily_average).bold().green()
    );
    println!();

    // By Model
    let mut model_map: HashMap<String, (f64, usize)> = HashMap::new();
    for s in sessions {
        let model = s.primary_model().to_string();
        let entry = model_map.entry(model).or_insert((0.0, 0));
        entry.0 += s.total_cost;
        entry.1 += 1;
    }
    let mut by_model: Vec<(String, f64, usize)> = model_map
        .into_iter()
        .map(|(model, (cost, count))| (model, cost, count))
        .collect();
    by_model.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    println!("  {}:", "By Model".bold());
    for (model, cost, count) in &by_model {
        let pct = if total > 0.0 {
            (cost / total) * 100.0
        } else {
            0.0
        };
        println!(
            "    {:<30} {}  ({:.1}%)  {} sessions",
            model,
            format!("${:.2}", cost).bold().green(),
            pct,
            count
        );
    }
    println!();

    // By Project (top 4 + "other")
    let mut project_map: HashMap<String, (f64, usize)> = HashMap::new();
    for s in sessions {
        let project = s.project.clone().unwrap_or_else(|| "unknown".to_string());
        let entry = project_map.entry(project).or_insert((0.0, 0));
        entry.0 += s.total_cost;
        entry.1 += 1;
    }
    let mut by_project: Vec<(String, f64, usize)> = project_map
        .into_iter()
        .map(|(project, (cost, count))| (project, cost, count))
        .collect();
    by_project.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    println!("  {}:", "By Project".bold());
    if by_project.len() <= 5 {
        for (project, cost, count) in &by_project {
            let pct = if total > 0.0 {
                (cost / total) * 100.0
            } else {
                0.0
            };
            println!(
                "    {:<30} {}  ({:.1}%)  {} sessions",
                project,
                format!("${:.2}", cost).bold().green(),
                pct,
                count
            );
        }
    } else {
        // Show top 4, group rest as "other"
        for (project, cost, count) in by_project.iter().take(4) {
            let pct = if total > 0.0 {
                (cost / total) * 100.0
            } else {
                0.0
            };
            println!(
                "    {:<30} {}  ({:.1}%)  {} sessions",
                project,
                format!("${:.2}", cost).bold().green(),
                pct,
                count
            );
        }
        let other_cost: f64 = by_project.iter().skip(4).map(|(_, c, _)| c).sum();
        let other_count: usize = by_project.iter().skip(4).map(|(_, _, n)| n).sum();
        let other_pct = if total > 0.0 {
            (other_cost / total) * 100.0
        } else {
            0.0
        };
        println!(
            "    {:<30} {}  ({:.1}%)  {} sessions",
            "other",
            format!("${:.2}", other_cost).bold().green(),
            other_pct,
            other_count
        );
    }
    println!();

    // --- YOUR WASTE ---
    println!(
        "{}",
        "--- YOUR WASTE (Optimization Opportunities) ---".bold()
    );
    println!();

    if recommendations.is_empty() {
        println!("  No optimization opportunities found. Nice work!");
        println!();
    } else {
        for rec in recommendations {
            let severity_str = match rec.severity {
                Severity::Critical => format!("[{}]", rec.severity).bold().red().to_string(),
                Severity::Warning => format!("[{}]", rec.severity).bold().yellow().to_string(),
                Severity::Info => format!("[{}]", rec.severity).bold().cyan().to_string(),
            };
            println!(
                "  {} {} - {}/mo savings",
                severity_str,
                rec.title.bold(),
                format!("${:.2}", rec.estimated_monthly_savings_usd).green()
            );
            println!("  {}", rec.explanation);
            println!("  Action: {}", rec.action);
            println!();
        }
    }

    // --- YOUR SAVINGS ---
    println!("{}", "--- YOUR SAVINGS (Summary) ---".bold());
    println!();

    let total_savings_raw: f64 = recommendations
        .iter()
        .map(|r| r.estimated_monthly_savings_usd)
        .sum();
    let current_monthly = total / days.max(1) as f64 * 30.0;
    // Cap total savings at current spend (recommendations can overlap)
    let total_savings = total_savings_raw.min(current_monthly * 0.85);
    let optimized_monthly = (current_monthly - total_savings).max(current_monthly * 0.15);
    let savings_pct = if current_monthly > 0.0 {
        (total_savings / current_monthly) * 100.0
    } else {
        0.0
    };

    println!("  If you followed all recommendations:");
    println!();
    println!(
        "    Current monthly spend:    {}",
        format!("${:.2}", current_monthly).bold().green()
    );
    println!(
        "    Optimized spend:          {}",
        format!("${:.2}", optimized_monthly).bold().green()
    );
    println!(
        "    Estimated savings:        {}/mo ({:.0}%)",
        format!("${:.2}", total_savings).green(),
        savings_pct
    );
    println!();

    // Only show actionable recommendations (with positive savings) in the ranked list
    let actionable: Vec<&Recommendation> = recommendations
        .iter()
        .filter(|r| r.estimated_monthly_savings_usd > 0.01)
        .collect();
    if !actionable.is_empty() {
        println!("  Recommendations ranked by impact:");
        for (i, rec) in actionable.iter().enumerate() {
            println!(
                "    {}. {:<40} -{}/mo",
                i + 1,
                rec.title,
                format!("${:.2}", rec.estimated_monthly_savings_usd).green()
            );
        }
        println!();
    }

    // Show forecast and billing info from recommendations
    for rec in recommendations {
        if rec.analyzer == "cost_forecast" {
            println!("  {}: {}", "Forecast".bold(), rec.explanation);
        }
        if rec.analyzer == "billing_advisor" && rec.estimated_monthly_savings_usd > 0.0 {
            println!("  {}: {}", "Billing".bold(), rec.explanation);
        }
    }
    if recommendations
        .iter()
        .any(|r| r.analyzer == "cost_forecast" || r.analyzer == "billing_advisor")
    {
        println!();
    }

    // Footer
    println!(
        "{}",
        "============================================================".bold()
    );
    println!(
        "{}",
        "  github.com/fermanjj/openspend  |  MIT License".bold()
    );
    println!(
        "{}",
        "============================================================".bold()
    );
    println!();
}
