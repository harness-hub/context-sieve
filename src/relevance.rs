use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;
use walkdir::{DirEntry, WalkDir};

use crate::error::{AppError, Result};
use crate::types::FileScore;

const STOPWORDS: &[&str] = &[
    "a", "an", "and", "are", "as", "at", "be", "but", "by", "for", "from", "if", "in", "into",
    "is", "it", "no", "not", "of", "on", "or", "so", "that", "the", "their", "there", "this",
    "to", "up", "with", "when", "while", "all", "using", "should", "must", "can", "will",
];

pub fn rank_files(
    repo: &Path,
    issue_text: &str,
    diff_text: &str,
) -> Result<(Vec<FileScore>, Vec<String>, Vec<String>)> {
    if !repo.is_dir() {
        return Err(AppError::InvalidPath(format!(
            "repo path is not a directory: {}",
            repo.display()
        )));
    }

    let issue_terms = normalize_terms(issue_text);
    let diff_terms = normalize_terms(diff_text);
    let target_symbols = extract_symbols(&format!("{issue_text}\n{diff_text}"));
    let diff_paths = extract_diff_paths(diff_text);
    let diff_path_set: HashSet<String> = diff_paths.iter().cloned().collect();

    let mut files = Vec::new();
    let mut term_map: HashMap<String, HashSet<String>> = HashMap::new();
    let mut symbol_map: HashMap<String, HashSet<String>> = HashMap::new();
    let mut symbol_to_files: HashMap<String, Vec<String>> = HashMap::new();

    for rel_path in collect_repo_files(repo)? {
        let abs_path = repo.join(&rel_path);
        let bytes = fs::read(&abs_path)?;
        if looks_binary(&abs_path, &bytes) {
            continue;
        }

        let content = String::from_utf8_lossy(&bytes);
        let mut terms = normalize_terms(&content).into_iter().collect::<HashSet<_>>();
        terms.extend(normalize_terms(&rel_path));

        let symbols = extract_symbols(&content);
        for symbol in &symbols {
            symbol_to_files
                .entry(symbol.clone())
                .or_default()
                .push(rel_path.clone());
        }

        term_map.insert(rel_path.clone(), terms);
        symbol_map.insert(rel_path.clone(), symbols.into_iter().collect());
        files.push(rel_path);
    }

    let mut scored = Vec::new();
    for rel_path in files {
        let terms = term_map
            .get(&rel_path)
            .ok_or_else(|| AppError::InvalidInput(format!("missing terms for {rel_path}")))?;
        let symbols = symbol_map
            .get(&rel_path)
            .ok_or_else(|| AppError::InvalidInput(format!("missing symbols for {rel_path}")))?;

        let issue_matches = overlap_terms(&issue_terms, terms);
        let diff_matches = overlap_terms(&diff_terms, terms);
        let direct_symbol_matches = overlap_symbols(&target_symbols, symbols);

        let issue_score = normalized_score(issue_matches.len(), issue_terms.len(), 45.0);
        let mut diff_score = normalized_score(diff_matches.len(), diff_terms.len(), 30.0);
        if diff_path_set.contains(&rel_path) {
            diff_score += 8.0;
        }

        let mut connectivity = 0.0f64;
        for symbol in &direct_symbol_matches {
            let fanout = symbol_to_files.get(symbol).map(|v| v.len()).unwrap_or(1) as f64;
            connectivity += 1.0 / fanout.max(1.0);
        }
        let symbol_score = (direct_symbol_matches.len() as f64 * 2.5) + (connectivity * 8.0);

        let total_score = issue_score + diff_score + symbol_score;
        if total_score <= 0.0 && !diff_path_set.contains(&rel_path) {
            continue;
        }

        let mut reasons = Vec::new();
        if !issue_matches.is_empty() {
            reasons.push(format!(
                "issue overlap: {}",
                summarize_terms(&issue_matches, 5)
            ));
        }
        if !diff_matches.is_empty() {
            reasons.push(format!("diff overlap: {}", summarize_terms(&diff_matches, 5)));
        }
        if !direct_symbol_matches.is_empty() {
            reasons.push(format!(
                "symbol overlap: {}",
                summarize_terms(&direct_symbol_matches, 5)
            ));
        }
        if diff_path_set.contains(&rel_path) {
            reasons.push("file appears in diff headers".to_string());
        }

        scored.push(FileScore {
            path: rel_path,
            total_score,
            issue_score,
            diff_score,
            symbol_score,
            git_score: 0.0,
            reasons,
        });
    }

    scored.sort_by(|a, b| {
        b.total_score
            .partial_cmp(&a.total_score)
            .unwrap_or(Ordering::Equal)
            .then_with(|| a.path.cmp(&b.path))
    });

    Ok((scored, issue_terms, diff_terms))
}

fn normalize_terms(text: &str) -> Vec<String> {
    let token_re = Regex::new(r"[A-Za-z0-9_]+").expect("valid term regex");
    let stop = STOPWORDS.iter().copied().collect::<HashSet<_>>();
    let mut seen = HashSet::new();
    let mut terms = Vec::new();

    for mat in token_re.find_iter(text) {
        let token = mat.as_str().to_ascii_lowercase();
        if token.len() < 3 || stop.contains(token.as_str()) {
            continue;
        }
        if seen.insert(token.clone()) {
            terms.push(token);
        }
    }
    terms
}

fn extract_symbols(text: &str) -> Vec<String> {
    let symbol_re = Regex::new(r"[A-Za-z_][A-Za-z0-9_]*").expect("valid symbol regex");
    let stop = STOPWORDS.iter().copied().collect::<HashSet<_>>();
    let mut seen = HashSet::new();
    let mut symbols = Vec::new();

    for mat in symbol_re.find_iter(text) {
        let token = mat.as_str().to_ascii_lowercase();
        if token.len() < 3 || stop.contains(token.as_str()) {
            continue;
        }
        if seen.insert(token.clone()) {
            symbols.push(token);
        }
    }
    symbols
}

fn overlap_terms(candidates: &[String], terms: &HashSet<String>) -> Vec<String> {
    let mut matches = candidates
        .iter()
        .filter(|token| terms.contains(*token))
        .cloned()
        .collect::<Vec<_>>();
    matches.sort();
    matches.dedup();
    matches
}

fn overlap_symbols(candidates: &[String], symbols: &HashSet<String>) -> Vec<String> {
    let mut matches = candidates
        .iter()
        .filter(|symbol| symbols.contains(*symbol))
        .cloned()
        .collect::<Vec<_>>();
    matches.sort();
    matches.dedup();
    matches
}

fn normalized_score(matches: usize, total: usize, max_weight: f64) -> f64 {
    if matches == 0 || total == 0 {
        return 0.0;
    }
    (matches as f64 / total as f64) * max_weight
}

fn summarize_terms(terms: &[String], limit: usize) -> String {
    terms.iter().take(limit).cloned().collect::<Vec<_>>().join(", ")
}

fn extract_diff_paths(diff_text: &str) -> Vec<String> {
    let mut paths = Vec::new();
    let mut seen = HashSet::new();

    for line in diff_text.lines() {
        if let Some(path) = line.strip_prefix("+++ b/") {
            let normalized = path.trim().to_string();
            if !normalized.is_empty() && seen.insert(normalized.clone()) {
                paths.push(normalized);
            }
            continue;
        }

        if let Some(rest) = line.strip_prefix("diff --git ") {
            let parts = rest.split_whitespace().collect::<Vec<_>>();
            if parts.len() >= 2 {
                let candidate = parts[1].strip_prefix("b/").unwrap_or(parts[1]).trim();
                if !candidate.is_empty() {
                    let normalized = candidate.to_string();
                    if seen.insert(normalized.clone()) {
                        paths.push(normalized);
                    }
                }
            }
        }
    }

    paths
}

fn collect_repo_files(repo: &Path) -> Result<Vec<String>> {
    let mut files = Vec::new();
    for entry in WalkDir::new(repo)
        .into_iter()
        .filter_entry(|entry| !is_ignored_dir(entry))
    {
        let entry = entry.map_err(|err| AppError::InvalidInput(format!("walkdir error: {err}")))?;
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        if is_ignored_extension(path) {
            continue;
        }
        let rel = path
            .strip_prefix(repo)
            .map_err(|_| AppError::InvalidPath(format!("failed to relativize path {}", path.display())))?;
        files.push(path_to_unix(rel));
    }
    files.sort();
    Ok(files)
}

fn is_ignored_dir(entry: &DirEntry) -> bool {
    if !entry.file_type().is_dir() {
        return false;
    }
    let name = entry.file_name().to_string_lossy();
    matches!(
        name.as_ref(),
        ".git" | "target" | ".idea" | ".vscode" | "node_modules"
    )
}

fn is_ignored_extension(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|ext| ext.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "pdf"
            | "zip"
            | "gz"
            | "jar"
            | "class"
            | "o"
            | "a"
            | "so"
            | "dylib"
            | "dll"
            | "exe"
            | "woff"
            | "woff2"
            | "ttf"
    )
}

fn looks_binary(path: &Path, bytes: &[u8]) -> bool {
    if is_ignored_extension(path) {
        return true;
    }
    bytes.iter().take(2048).any(|byte| *byte == 0)
}

fn path_to_unix(path: &Path) -> String {
    let mut out = PathBuf::new();
    for component in path.components() {
        out.push(component.as_os_str());
    }
    out.to_string_lossy().replace('\\', "/")
}
