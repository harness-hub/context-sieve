use std::fs;
use std::path::Path;
use std::process::Command as ProcessCommand;

use assert_cmd::Command;
use context_sieve::token_packing;
use context_sieve::types::FileScore;
use serde_json::Value;
use tempfile::tempdir;

fn score(path: &str, total_score: f64) -> FileScore {
    FileScore {
        path: path.to_string(),
        total_score,
        issue_score: 0.0,
        diff_score: 0.0,
        symbol_score: 0.0,
        git_score: 0.0,
        reasons: Vec::new(),
    }
}

fn write_file(repo: &Path, rel_path: &str, content: &str) {
    let path = repo.join(rel_path);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("parent directories should be created");
    }
    fs::write(path, content).expect("file should be written");
}

fn run_git(repo: &Path, args: &[&str]) {
    let output = ProcessCommand::new("git")
        .args(args)
        .current_dir(repo)
        .output()
        .expect("git command should execute");

    assert!(
        output.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn provider_config_openai_budget_math_is_applied() {
    let provider = token_packing::provider_config(" OpenAI ").expect("openai should be supported");
    assert_eq!(provider.name, "openai");
    assert_eq!(provider.reserved_overhead, 900);
    assert_eq!(provider.chars_per_token, 4);

    let repo = tempdir().expect("tempdir should be created");
    fs::write(repo.path().join("fit.txt"), "abcdefgh").expect("file should be written");

    let packed = token_packing::pack_ranked(repo.path(), &[score("fit.txt", 1.0)], " OPENAI ", 910)
        .expect("packing should succeed");

    assert_eq!(packed.provider.name, "openai");
    assert_eq!(packed.usable_budget, 10);
    assert_eq!(packed.used_tokens, 2);
    assert_eq!(packed.entries.len(), 1);
}

#[test]
fn pack_ranked_truncates_and_tracks_dropped_entries() {
    let repo = tempdir().expect("tempdir should be created");
    fs::write(repo.path().join("alpha.txt"), "aaaaaaaaaaaaaaaaaaaa")
        .expect("alpha should be written");
    fs::write(repo.path().join("beta.txt"), "bbbbbbbb").expect("beta should be written");
    fs::write(repo.path().join("gamma.txt"), "cccc").expect("gamma should be written");

    let scores = vec![
        score("alpha.txt", 3.0),
        score("beta.txt", 2.0),
        score("gamma.txt", 1.0),
    ];

    let packed = token_packing::pack_ranked(repo.path(), &scores, "openai", 906)
        .expect("packing should succeed");

    assert_eq!(packed.entries.len(), 2);
    assert_eq!(packed.entries[0].path, "alpha.txt");
    assert_eq!(packed.entries[0].estimated_tokens, 5);
    assert_eq!(packed.entries[1].path, "beta.txt");
    assert_eq!(packed.entries[1].estimated_tokens, 1);
    assert_eq!(packed.entries[1].content, "bbbb");
    assert_eq!(packed.used_tokens, 6);
    assert!(packed
        .dropped
        .iter()
        .any(|reason| reason.contains("gamma.txt") && reason.contains("budget exhausted")));
}

#[test]
fn pack_ranked_drops_empty_file_with_reason() {
    let repo = tempdir().expect("tempdir should be created");
    fs::write(repo.path().join("empty.txt"), "").expect("empty file should be written");

    let packed = token_packing::pack_ranked(repo.path(), &[score("empty.txt", 1.0)], "openai", 905)
        .expect("packing should succeed");

    assert!(packed.entries.is_empty());
    assert!(packed
        .dropped
        .iter()
        .any(|reason| reason.contains("empty.txt") && reason.contains("file is empty")));
}

#[test]
fn pack_ranked_uses_path_as_deterministic_tiebreaker_for_equal_scores() {
    let repo = tempdir().expect("tempdir should be created");
    fs::write(repo.path().join("b.txt"), "bbbb").expect("b should be written");
    fs::write(repo.path().join("a.txt"), "aaaa").expect("a should be written");

    let packed = token_packing::pack_ranked(
        repo.path(),
        &[score("b.txt", 1.0), score("a.txt", 1.0)],
        "openai",
        910,
    )
    .expect("packing should succeed");

    assert_eq!(packed.entries.len(), 2);
    assert_eq!(packed.entries[0].path, "a.txt");
    assert_eq!(packed.entries[1].path, "b.txt");
}

#[test]
fn cli_pack_smoke_emits_provider_and_entries_dropped_shape() {
    let temp = tempdir().expect("tempdir should be created");
    let repo = temp.path().join("repo");
    fs::create_dir_all(&repo).expect("repo dir should be created");

    write_file(
        &repo,
        "src/main.rs",
        "fn main() {\n    println!(\"wire rank and pack workflows\");\n}\n",
    );
    write_file(
        &repo,
        "README.md",
        "# context-sieve\n\nUsage updates for rank, pack, bundle, and preflight.\n",
    );

    run_git(&repo, &["init", "-q"]);
    run_git(&repo, &["add", "."]);
    run_git(
        &repo,
        &[
            "-c",
            "user.name=Test User",
            "-c",
            "user.email=test@example.com",
            "commit",
            "-qm",
            "initial",
        ],
    );

    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir should exist");
    let issue_fixture = fs::read_to_string(Path::new(&manifest_dir).join("tests/fixtures/issue.txt"))
        .expect("issue fixture should be readable");
    let diff_fixture = fs::read_to_string(Path::new(&manifest_dir).join("tests/fixtures/change.diff"))
        .expect("diff fixture should be readable");

    let issue_path = temp.path().join("issue.txt");
    let diff_path = temp.path().join("change.diff");
    fs::write(&issue_path, issue_fixture).expect("issue file should be written");
    fs::write(&diff_path, diff_fixture).expect("diff file should be written");

    let assert = Command::cargo_bin("context-sieve")
        .expect("binary should build")
        .arg("pack")
        .arg("--repo")
        .arg(&repo)
        .arg("--issue")
        .arg(&issue_path)
        .arg("--diff")
        .arg(&diff_path)
        .arg("--provider")
        .arg(" OpenAI ")
        .arg("--budget")
        .arg("1200")
        .assert()
        .success();

    let output = assert.get_output().stdout.clone();
    let json: Value = serde_json::from_slice(&output).expect("pack output should be valid json");

    assert_eq!(json["provider"]["name"], "openai");
    assert_eq!(json["provider"]["chars_per_token"], 4);

    let entries = json["entries"].as_array().expect("entries should be an array");
    assert!(!entries.is_empty(), "entries should not be empty");
    assert!(entries[0].get("path").is_some());
    assert!(entries[0].get("estimated_tokens").is_some());
    assert!(entries[0].get("content").is_some());

    let dropped = json["dropped"].as_array().expect("dropped should be an array");
    if let Some(first) = dropped.first() {
        assert!(first.is_string(), "dropped reasons should be strings");
    }
}
