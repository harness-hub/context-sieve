use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::Command;

use crate::error::{AppError, Result};
use crate::types::FileScore;

pub fn apply_git_signals(repo: &Path, scores: &mut [FileScore]) -> Result<()> {
    if scores.is_empty() {
        return Ok(());
    }

    let changed_files = git_line_set(repo, &["diff", "--name-only"])?;
    let tracked_files = git_line_set(repo, &["ls-files"])?;
    let churn = recent_churn(repo)?;

    for score in scores.iter_mut() {
        let mut delta = 0.0f64;

        if changed_files.contains(&score.path) {
            delta += 8.0;
            score
                .reasons
                .push("git signal: file currently changed".to_string());
        }

        if let Some(change_count) = churn.get(&score.path) {
            let churn_boost = ((*change_count as f64).ln_1p() * 2.0).min(6.0);
            if churn_boost > 0.0 {
                delta += churn_boost;
                score.reasons.push(format!(
                    "git signal: recent churn {} commits (+{:.2})",
                    change_count, churn_boost
                ));
            }
        }

        if tracked_files.contains(&score.path) {
            if let Some(share) = dominant_author_share(repo, &score.path)? {
                if share >= 0.9 {
                    delta -= 1.5;
                    score.reasons.push(format!(
                        "git signal: ownership concentrated ({:.0}%)",
                        share * 100.0
                    ));
                } else if share >= 0.6 {
                    delta += 1.0;
                    score.reasons.push(format!(
                        "git signal: ownership moderate ({:.0}%)",
                        share * 100.0
                    ));
                } else {
                    delta += 2.0;
                    score.reasons.push(format!(
                        "git signal: ownership distributed ({:.0}% dominant)",
                        share * 100.0
                    ));
                }
            }
        }

        score.git_score += delta;
        score.total_score += delta;
    }

    scores.sort_by(|a, b| {
        b.total_score
            .partial_cmp(&a.total_score)
            .unwrap_or(Ordering::Equal)
            .then_with(|| a.path.cmp(&b.path))
    });

    Ok(())
}

fn recent_churn(repo: &Path) -> Result<HashMap<String, usize>> {
    let output = run_git(repo, &["log", "--name-only", "--since=90.days", "--pretty=format:"])?;
    let mut counts: HashMap<String, usize> = HashMap::new();
    for line in output.lines() {
        let path = line.trim();
        if path.is_empty() {
            continue;
        }
        *counts.entry(path.to_string()).or_insert(0) += 1;
    }
    Ok(counts)
}

fn dominant_author_share(repo: &Path, file: &str) -> Result<Option<f64>> {
    let output = run_git(repo, &["blame", "--line-porcelain", "--", file])?;
    let mut by_author: HashMap<String, usize> = HashMap::new();
    let mut total_lines = 0usize;

    for line in output.lines() {
        if let Some(author) = line.strip_prefix("author ") {
            *by_author.entry(author.to_string()).or_insert(0) += 1;
            total_lines += 1;
        }
    }

    if total_lines == 0 {
        return Ok(None);
    }

    let dominant = by_author.values().copied().max().unwrap_or(0);
    Ok(Some(dominant as f64 / total_lines as f64))
}

fn git_line_set(repo: &Path, args: &[&str]) -> Result<HashSet<String>> {
    let output = run_git(repo, args)?;
    Ok(output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(ToOwned::to_owned)
        .collect())
}

fn run_git(repo: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git").args(args).current_dir(repo).output()?;
    if !output.status.success() {
        let command = format!("git {}", args.join(" "));
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(AppError::GitCommandFailure { command, stderr });
    }
    Ok(String::from_utf8(output.stdout)?)
}
