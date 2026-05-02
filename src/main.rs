mod bundle;
mod error;
mod hooks;
mod relevance;
mod repo_signals;
mod token_packing;
mod types;

use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::time::{SystemTime, UNIX_EPOCH};

use clap::{Args, Parser, Subcommand};
use serde::Serialize;

use crate::bundle::write_bundle;
use crate::error::{AppError, Result};
use crate::hooks::run_preflight;
use crate::relevance::rank_files;
use crate::repo_signals::apply_git_signals;
use crate::token_packing::pack_ranked;
use crate::types::{Bundle, PackResponse, RankResponse};

#[derive(Debug, Parser)]
#[command(name = "context-sieve")]
#[command(about = "Rank and pack repository context from issue+diff signals")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    Rank(CommonArgs),
    Pack(PackArgs),
    Bundle(BundleArgs),
    Preflight(PackArgs),
}

#[derive(Debug, Clone, Args)]
struct CommonArgs {
    #[arg(long)]
    repo: PathBuf,
    #[arg(long)]
    issue: PathBuf,
    #[arg(long)]
    diff: PathBuf,
}

#[derive(Debug, Clone, Args)]
struct PackArgs {
    #[command(flatten)]
    common: CommonArgs,
    #[arg(long)]
    provider: String,
    #[arg(long)]
    budget: usize,
}

#[derive(Debug, Clone, Args)]
struct BundleArgs {
    #[command(flatten)]
    pack: PackArgs,
    #[arg(long)]
    out: PathBuf,
}

#[derive(Debug, Serialize)]
struct PreflightResponse {
    ok: bool,
    provider: String,
    budget: usize,
    used_tokens: usize,
    packed_entries: usize,
}

fn main() {
    if let Err(err) = run() {
        eprintln!("{err}");
        process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Rank(args) => {
            let rank = run_rank_workflow(&args)?;
            print_json(&rank)
        }
        Commands::Pack(args) => {
            let (_, pack) = run_pack_workflow(&args)?;
            print_json(&pack)
        }
        Commands::Bundle(args) => {
            let (rank, pack) = run_pack_workflow(&args.pack)?;
            let bundle = Bundle {
                generated_at: now_unix_seconds()?,
                rank,
                pack,
            };
            write_bundle(&args.out, &bundle)?;
            #[derive(Serialize)]
            struct BundleAck {
                ok: bool,
                out: String,
            }
            print_json(&BundleAck {
                ok: true,
                out: args.out.to_string_lossy().to_string(),
            })
        }
        Commands::Preflight(args) => {
            let (issue_text, diff_text) = read_issue_and_diff(&args.common)?;
            let packed = run_preflight(
                &args.common.repo,
                &issue_text,
                &diff_text,
                &args.provider,
                args.budget,
            )?;
            print_json(&PreflightResponse {
                ok: true,
                provider: args.provider,
                budget: args.budget,
                used_tokens: packed.used_tokens,
                packed_entries: packed.entries.len(),
            })
        }
    }
}

fn run_rank_workflow(args: &CommonArgs) -> Result<RankResponse> {
    let (issue_text, diff_text) = read_issue_and_diff(args)?;
    let (mut files, issue_terms, diff_terms) = rank_files(&args.repo, &issue_text, &diff_text)?;
    apply_git_signals(&args.repo, &mut files)?;

    Ok(RankResponse {
        repo: args.repo.to_string_lossy().to_string(),
        issue_terms,
        diff_terms,
        files,
    })
}

fn run_pack_workflow(args: &PackArgs) -> Result<(RankResponse, PackResponse)> {
    let rank = run_rank_workflow(&args.common)?;
    let pack = pack_ranked(&args.common.repo, &rank.files, &args.provider, args.budget)?;
    Ok((rank, pack))
}

fn read_issue_and_diff(args: &CommonArgs) -> Result<(String, String)> {
    ensure_repo(&args.repo)?;
    ensure_file(&args.issue, "issue")?;
    ensure_file(&args.diff, "diff")?;

    let issue_text = fs::read_to_string(&args.issue).map_err(|err| {
        AppError::InvalidInput(format!(
            "failed reading issue file '{}': {err}",
            args.issue.display()
        ))
    })?;
    let diff_text = fs::read_to_string(&args.diff).map_err(|err| {
        AppError::InvalidInput(format!(
            "failed reading diff file '{}': {err}",
            args.diff.display()
        ))
    })?;
    Ok((issue_text, diff_text))
}

fn ensure_repo(repo: &Path) -> Result<()> {
    if !repo.exists() {
        return Err(AppError::InvalidPath(format!(
            "repo path does not exist: {}",
            repo.display()
        )));
    }
    if !repo.is_dir() {
        return Err(AppError::InvalidPath(format!(
            "repo path is not a directory: {}",
            repo.display()
        )));
    }
    Ok(())
}

fn ensure_file(path: &Path, label: &str) -> Result<()> {
    if !path.exists() {
        return Err(AppError::InvalidPath(format!(
            "{label} path does not exist: {}",
            path.display()
        )));
    }
    if !path.is_file() {
        return Err(AppError::InvalidPath(format!(
            "{label} path is not a file: {}",
            path.display()
        )));
    }
    Ok(())
}

fn print_json<T: Serialize>(value: &T) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

fn now_unix_seconds() -> Result<String> {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|err| AppError::InvalidInput(format!("system clock error: {err}")))?
        .as_secs();
    Ok(ts.to_string())
}
