use std::fs;
use std::path::Path;
use std::process::Command;

use assert_cmd::Command as AssertCommand;
use context_sieve::error::AppError;
use context_sieve::hooks;
use serde_json::Value;
use tempfile::{tempdir, TempDir};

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
        String::from_utf8_lossy(&output.stderr)
    );
}

fn write_file(repo: &Path, rel_path: &str, content: &str) {
    let path = repo.join(rel_path);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("parent directories should be created");
    }
    fs::write(path, content).expect("file should be written");
}

fn init_repo_with_file(rel_path: &str, content: &str) -> TempDir {
    let repo = tempdir().expect("tempdir should be created");
    write_file(repo.path(), rel_path, content);

    run_git(repo.path(), &["init", "-q"]);
    run_git(repo.path(), &["add", "."]);
    run_git(
        repo.path(),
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

    repo
}

fn diff_for(path: &str) -> String {
    format!(
        "diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n@@ -1 +1 @@\n-old\n+new\n"
    )
}

#[test]
fn run_preflight_succeeds_for_valid_inputs() {
    let repo = init_repo_with_file(
        "src/main.rs",
        "pub fn parser_feature() { println!(\"parser\"); }\n",
    );

    let issue_text = "Fix parser_feature behavior in parser flow";
    let diff_text = diff_for("src/main.rs");

    let packed = hooks::run_preflight(repo.path(), issue_text, &diff_text, "openai", 1200)
        .expect("preflight should succeed");

    assert_eq!(packed.provider.name, "openai");
    assert!(!packed.entries.is_empty(), "expected at least one packed entry");
    assert!(packed.entries.iter().any(|entry| entry.path == "src/main.rs"));
}

#[test]
fn run_preflight_rejects_zero_budget() {
    let repo = init_repo_with_file(
        "src/main.rs",
        "pub fn parser_feature() { println!(\"parser\"); }\n",
    );

    let err = hooks::run_preflight(
        repo.path(),
        "Fix parser_feature behavior",
        &diff_for("src/main.rs"),
        "openai",
        0,
    )
    .expect_err("zero budget should fail");

    match err {
        AppError::InvalidInput(message) => {
            assert!(message.contains("budget must be greater than zero"));
        }
        other => panic!("expected invalid input error, got {other:?}"),
    }
}

#[test]
fn run_preflight_errors_when_nothing_can_be_packed() {
    let repo = init_repo_with_file("empty.txt", "");

    let err = hooks::run_preflight(
        repo.path(),
        "Handle empty context file",
        &diff_for("empty.txt"),
        "openai",
        905,
    )
    .expect_err("preflight should fail when no entries are packed");

    match err {
        AppError::InvalidInput(message) => {
            assert!(message.contains("no files were packed"));
        }
        other => panic!("expected invalid input error, got {other:?}"),
    }
}

#[test]
fn run_preflight_rejects_unsupported_provider() {
    let repo = init_repo_with_file(
        "src/main.rs",
        "pub fn parser_feature() { println!(\"parser\"); }\n",
    );

    let err = hooks::run_preflight(
        repo.path(),
        "Fix parser_feature behavior",
        &diff_for("src/main.rs"),
        "unsupported-provider",
        1200,
    )
    .expect_err("unsupported provider should fail");

    match err {
        AppError::UnsupportedProvider(provider) => {
            assert_eq!(provider, "unsupported-provider");
        }
        other => panic!("expected unsupported provider error, got {other:?}"),
    }
}

#[test]
fn cli_preflight_smoke_outputs_success_json() {
    let repo = init_repo_with_file(
        "src/main.rs",
        "pub fn parser_feature() { println!(\"parser\"); }\n",
    );
    write_file(repo.path(), "README.md", "# context-sieve\n");

    let issue_path = repo.path().join("issue.txt");
    let diff_path = repo.path().join("change.diff");
    fs::write(&issue_path, include_str!("fixtures/issue.txt")).expect("issue fixture should be written");
    fs::write(&diff_path, include_str!("fixtures/change.diff")).expect("diff fixture should be written");

    let assert = AssertCommand::cargo_bin("context-sieve")
        .expect("binary should exist")
        .arg("preflight")
        .arg("--repo")
        .arg(repo.path())
        .arg("--issue")
        .arg(&issue_path)
        .arg("--diff")
        .arg(&diff_path)
        .arg("--provider")
        .arg("openai")
        .arg("--budget")
        .arg("1200")
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let payload: Value =
        serde_json::from_str(&stdout).expect("preflight command should output valid json");

    assert_eq!(payload.get("ok").and_then(Value::as_bool), Some(true));
    assert_eq!(payload.get("provider").and_then(Value::as_str), Some("openai"));
    assert!(payload
        .get("packed_entries")
        .and_then(Value::as_u64)
        .expect("packed_entries should be present")
        > 0);
}
