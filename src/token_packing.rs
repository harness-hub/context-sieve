use std::cmp::Ordering;
use std::fs;
use std::path::Path;

use crate::error::{AppError, Result};
use crate::types::{FileScore, PackResponse, PackedEntry, ProviderConfig};

pub fn provider_config(name: &str) -> Result<ProviderConfig> {
    let normalized = name.trim().to_ascii_lowercase();
    let (reserved_overhead, chars_per_token) = match normalized.as_str() {
        "openai" => (900, 4),
        "anthropic" => (1_000, 4),
        "gemini" => (700, 4),
        _ => return Err(AppError::UnsupportedProvider(name.to_string())),
    };

    Ok(ProviderConfig {
        name: normalized,
        reserved_overhead,
        chars_per_token,
    })
}

pub fn estimate_tokens(content: &str, chars_per_token: usize) -> usize {
    if content.is_empty() {
        return 0;
    }
    if chars_per_token == 0 {
        return content.chars().count();
    }

    let chars = content.chars().count();
    (chars + chars_per_token - 1) / chars_per_token
}

pub fn pack_ranked(
    repo: &Path,
    scores: &[FileScore],
    provider: &str,
    budget: usize,
) -> Result<PackResponse> {
    let config = provider_config(provider)?;
    if budget <= config.reserved_overhead {
        return Err(AppError::InvalidInput(format!(
            "budget ({budget}) must be greater than provider overhead ({})",
            config.reserved_overhead
        )));
    }

    let usable_budget = budget - config.reserved_overhead;
    let mut remaining_budget = usable_budget;
    let mut dropped = Vec::new();
    let mut entries = Vec::new();

    let mut ranked = scores.to_vec();
    ranked.sort_by(|a, b| {
        b.total_score
            .partial_cmp(&a.total_score)
            .unwrap_or(Ordering::Equal)
            .then_with(|| a.path.cmp(&b.path))
    });

    for score in ranked {
        let rel_path = score.path.clone();
        if remaining_budget == 0 {
            dropped.push(format!("{rel_path}: budget exhausted"));
            continue;
        }

        let absolute_path = repo.join(&rel_path);
        let content = match fs::read(&absolute_path) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(err) => {
                dropped.push(format!("{rel_path}: failed to read file ({err})"));
                continue;
            }
        };

        if content.is_empty() {
            dropped.push(format!("{rel_path}: file is empty"));
            continue;
        }

        let estimated_full = estimate_tokens(&content, config.chars_per_token);
        if estimated_full <= remaining_budget {
            entries.push(PackedEntry {
                path: rel_path,
                score: score.total_score,
                estimated_tokens: estimated_full,
                content,
            });
            remaining_budget -= estimated_full;
            continue;
        }

        let max_chars = remaining_budget.saturating_mul(config.chars_per_token);
        let truncated = truncate_to_chars(&content, max_chars);
        if truncated.is_empty() {
            dropped.push(format!("{rel_path}: remaining budget too small"));
            continue;
        }

        let truncated_tokens = estimate_tokens(&truncated, config.chars_per_token);
        if truncated_tokens == 0 || truncated_tokens > remaining_budget {
            dropped.push(format!("{rel_path}: could not fit in remaining budget"));
            continue;
        }

        entries.push(PackedEntry {
            path: rel_path,
            score: score.total_score,
            estimated_tokens: truncated_tokens,
            content: truncated,
        });
        remaining_budget -= truncated_tokens;
    }

    let used_tokens = usable_budget - remaining_budget;
    Ok(PackResponse {
        provider: config,
        budget,
        usable_budget,
        used_tokens,
        entries,
        dropped,
    })
}

fn truncate_to_chars(content: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }

    if content.chars().count() <= max_chars {
        return content.to_string();
    }

    content.chars().take(max_chars).collect()
}
