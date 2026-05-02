use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;

pub fn create_temp_repo() -> TempDir {
    let repo = tempfile::tempdir().expect("failed to create temp repo");
    run_git(repo.path(), &["init", "--quiet"]);
    run_git(repo.path(), &["config", "user.name", "Test User"]);
    run_git(repo.path(), &["config", "user.email", "test@example.com"]);
    run_git(repo.path(), &["config", "commit.gpgsign", "false"]);
    repo
}

#[allow(dead_code)]
pub fn init_repo_with_committed_file(rel_path: &str, content: impl AsRef<[u8]>) -> TempDir {
    let repo = create_temp_repo();
    write_file(repo.path(), rel_path, content);
    git_commit_all_with_author(repo.path(), "Test User", "test@example.com", "initial");
    repo
}

pub fn write_file(repo: &Path, rel_path: &str, content: impl AsRef<[u8]>) {
    let full_path: PathBuf = repo.join(rel_path);
    if let Some(parent) = full_path.parent() {
        fs::create_dir_all(parent).expect("failed to create parent directories");
    }
    fs::write(&full_path, content).expect("failed to write file");
}

#[allow(dead_code)]
pub fn write_issue_and_diff_files(
    repo: &Path,
    issue_text: &str,
    diff_text: &str,
) -> (PathBuf, PathBuf) {
    let issue_path = repo.join("fixtures/issue.txt");
    let diff_path = repo.join("fixtures/diff.patch");
    write_file(repo, "fixtures/issue.txt", issue_text);
    write_file(repo, "fixtures/diff.patch", diff_text);
    (issue_path, diff_path)
}

pub fn run_git(repo: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(args)
        .current_dir(repo)
        .output()
        .expect("failed to run git command");

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        panic!("git {:?} failed: {}", args, stderr.trim());
    }

    String::from_utf8(output.stdout).expect("git output is not utf-8")
}

#[allow(dead_code)]
pub fn git_commit_all_with_author(repo: &Path, name: &str, email: &str, message: &str) {
    run_git(repo, &["add", "-A"]);

    let output = Command::new("git")
        .args(["commit", "--quiet", "-m", message])
        .env("GIT_AUTHOR_NAME", name)
        .env("GIT_AUTHOR_EMAIL", email)
        .env("GIT_COMMITTER_NAME", name)
        .env("GIT_COMMITTER_EMAIL", email)
        .current_dir(repo)
        .output()
        .expect("failed to run git commit");

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        panic!("git commit failed: {}", stderr.trim());
    }
}

pub fn sample_issue_and_diff(issue_text: &str, diff_paths: &[&str]) -> (String, String) {
    let mut diff_text = String::new();
    for path in diff_paths {
        diff_text.push_str(&format!(
            "diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n@@ -1 +1 @@\n-old\n+new\n"
        ));
    }
    (issue_text.to_string(), diff_text)
}

#[allow(dead_code)]
pub fn cli_cmd() -> assert_cmd::Command {
    assert_cmd::Command::cargo_bin("context-sieve")
        .expect("context-sieve binary should be available in tests")
}
