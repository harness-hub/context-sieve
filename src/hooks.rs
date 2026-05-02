use std::path::Path;

use crate::error::{AppError, Result};
use crate::relevance::rank_files;
use crate::repo_signals::apply_git_signals;
use crate::token_packing::{pack_ranked, provider_config};
use crate::types::PackResponse;

pub fn run_preflight(
    repo: &Path,
    issue_text: &str,
    diff_text: &str,
    provider: &str,
    budget: usize,
) -> Result<PackResponse> {
    if budget == 0 {
        return Err(AppError::InvalidInput(
            "budget must be greater than zero".to_string(),
        ));
    }

    provider_config(provider)?;

    let (mut ranked, _, _) = rank_files(repo, issue_text, diff_text)?;
    apply_git_signals(repo, &mut ranked)?;

    let packed = pack_ranked(repo, &ranked, provider, budget)?;
    if packed.entries.is_empty() {
        return Err(AppError::InvalidInput(
            "preflight failed: no files were packed".to_string(),
        ));
    }

    Ok(packed)
}
