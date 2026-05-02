use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileScore {
    pub path: String,
    pub total_score: f64,
    pub issue_score: f64,
    pub diff_score: f64,
    pub symbol_score: f64,
    pub git_score: f64,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RankResponse {
    pub repo: String,
    pub issue_terms: Vec<String>,
    pub diff_terms: Vec<String>,
    pub files: Vec<FileScore>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    pub name: String,
    pub reserved_overhead: usize,
    pub chars_per_token: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackedEntry {
    pub path: String,
    pub score: f64,
    pub estimated_tokens: usize,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackResponse {
    pub provider: ProviderConfig,
    pub budget: usize,
    pub usable_budget: usize,
    pub used_tokens: usize,
    pub entries: Vec<PackedEntry>,
    pub dropped: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bundle {
    pub generated_at: String,
    pub rank: RankResponse,
    pub pack: PackResponse,
}
