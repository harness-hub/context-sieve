use std::path::PathBuf;

use assert_cmd::Command;
use predicates::str::contains;

fn repo_path() -> String {
    env!("CARGO_MANIFEST_DIR").to_string()
}

fn fixture(name: &str) -> String {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests");
    path.push("fixtures");
    path.push(name);
    path.to_string_lossy().to_string()
}

#[test]
fn rank_smoke_outputs_files_json() {
    let repo = repo_path();
    let issue = fixture("issue.txt");
    let diff = fixture("change.diff");

    let mut cmd = Command::cargo_bin("context-sieve").expect("binary should build");
    cmd.args([
        "rank",
        "--repo",
        repo.as_str(),
        "--issue",
        issue.as_str(),
        "--diff",
        diff.as_str(),
    ]);

    cmd.assert().success().stdout(contains("\"files\""));
}

#[test]
fn pack_smoke_outputs_entries_json() {
    let repo = repo_path();
    let issue = fixture("issue.txt");
    let diff = fixture("change.diff");

    let mut cmd = Command::cargo_bin("context-sieve").expect("binary should build");
    cmd.args([
        "pack",
        "--repo",
        repo.as_str(),
        "--issue",
        issue.as_str(),
        "--diff",
        diff.as_str(),
        "--provider",
        "openai",
        "--budget",
        "8000",
    ]);

    cmd.assert().success().stdout(contains("\"entries\""));
}
