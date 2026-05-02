use std::fs;
use std::path::Path;
use std::process::Command;

use context_sieve::bundle;
use context_sieve::types::{
    Bundle, FileScore, PackResponse, PackedEntry, ProviderConfig, RankResponse,
};
use tempfile::tempdir;

fn sample_bundle() -> Bundle {
    Bundle {
        generated_at: "1700000000".to_string(),
        rank: RankResponse {
            repo: "sample-repo".to_string(),
            issue_terms: vec!["parser".to_string()],
            diff_terms: vec!["token".to_string()],
            files: vec![FileScore {
                path: "src/lib.rs".to_string(),
                total_score: 15.0,
                issue_score: 10.0,
                diff_score: 3.0,
                symbol_score: 2.0,
                git_score: 0.0,
                reasons: vec!["issue overlap".to_string()],
            }],
        },
        pack: PackResponse {
            provider: ProviderConfig {
                name: "openai".to_string(),
                reserved_overhead: 900,
                chars_per_token: 4,
            },
            budget: 1200,
            usable_budget: 300,
            used_tokens: 20,
            entries: vec![PackedEntry {
                path: "src/lib.rs".to_string(),
                score: 15.0,
                estimated_tokens: 20,
                content: "fn parse() {}".to_string(),
            }],
            dropped: vec!["src/old.rs: budget exhausted".to_string()],
        },
    }
}

fn run_git(repo: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args(args)
        .current_dir(repo)
        .output()
        .expect("git command should execute");

    assert!(
        output.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&output.stderr).trim()
    );
}

#[test]
fn write_bundle_creates_parent_directories_and_round_trips_json() {
    let temp = tempdir().expect("tempdir should be created");
    let out_path = temp.path().join("nested/output/context/bundle.json");
    let bundle = sample_bundle();

    bundle::write_bundle(&out_path, &bundle).expect("bundle should be written");

    assert!(out_path.exists(), "bundle file should exist");
    assert!(out_path
        .parent()
        .expect("bundle should have parent")
        .is_dir());

    let saved = fs::read_to_string(&out_path).expect("bundle json should be readable");
    let decoded: Bundle = serde_json::from_str(&saved).expect("bundle json should deserialize");

    assert_eq!(decoded.generated_at, bundle.generated_at);
    assert_eq!(decoded.rank.repo, bundle.rank.repo);
    assert_eq!(decoded.rank.files.len(), 1);
    assert_eq!(decoded.rank.files[0].path, "src/lib.rs");
    assert_eq!(decoded.pack.provider.name, "openai");
    assert_eq!(decoded.pack.entries.len(), 1);
    assert_eq!(decoded.pack.entries[0].path, "src/lib.rs");
    assert_eq!(decoded.pack.dropped.len(), 1);
}

#[test]
fn bundle_cli_writes_nested_output_and_returns_ack_json() {
    let temp = tempdir().expect("tempdir should be created");
    let repo_path = temp.path().join("repo");
    fs::create_dir_all(repo_path.join("src")).expect("repo dirs should be created");
    fs::write(
        repo_path.join("src/lib.rs"),
        "pub fn parse_ticket_id(raw: &str) -> String { raw.trim().to_string() }\n",
    )
    .expect("repo file should be written");

    run_git(&repo_path, &["init", "--quiet"]);
    run_git(&repo_path, &["config", "user.name", "Test User"]);
    run_git(&repo_path, &["config", "user.email", "test@example.com"]);
    run_git(&repo_path, &["config", "commit.gpgsign", "false"]);
    run_git(&repo_path, &["add", "."]);
    run_git(&repo_path, &["commit", "--quiet", "-m", "initial"]);

    let issue_path = temp.path().join("issue.txt");
    fs::write(
        &issue_path,
        "Fix parse_ticket_id behavior in parser flow for src/lib.rs\n",
    )
    .expect("issue file should be written");

    let diff_path = temp.path().join("change.diff");
    fs::write(
        &diff_path,
        "diff --git a/src/lib.rs b/src/lib.rs\n--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1 +1 @@\n-old\n+new\n",
    )
    .expect("diff file should be written");

    let out_path = temp
        .path()
        .join("nested/parent/dirs/cli-bundle/bundle.json");
    let expected_out = out_path.to_string_lossy().to_string();
    let output = Command::new(env!("CARGO_BIN_EXE_context-sieve"))
        .arg("bundle")
        .arg("--repo")
        .arg(&repo_path)
        .arg("--issue")
        .arg(&issue_path)
        .arg("--diff")
        .arg(&diff_path)
        .arg("--provider")
        .arg("openai")
        .arg("--budget")
        .arg("1200")
        .arg("--out")
        .arg(&out_path)
        .output()
        .expect("bundle command should execute");

    assert!(
        output.status.success(),
        "bundle command failed.\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let ack: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("command should emit json ack");
    assert_eq!(ack.get("ok").and_then(serde_json::Value::as_bool), Some(true));
    assert_eq!(
        ack.get("out").and_then(serde_json::Value::as_str),
        Some(expected_out.as_str())
    );

    assert!(out_path.exists(), "bundle output file should exist");

    let written = fs::read_to_string(&out_path).expect("bundle file should be readable");
    let bundle: Bundle = serde_json::from_str(&written).expect("bundle should deserialize");

    assert!(!bundle.generated_at.is_empty());
    assert_eq!(bundle.rank.repo, repo_path.to_string_lossy().to_string());
    assert!(bundle.rank.files.iter().any(|file| file.path == "src/lib.rs"));
    assert_eq!(bundle.pack.provider.name, "openai");
    assert_eq!(bundle.pack.budget, 1200);
    assert!(bundle.pack.entries.iter().any(|entry| entry.path == "src/lib.rs"));
}
