mod support;

use context_sieve::relevance::rank_files;
use serde_json::Value;

use support::{
    cli_cmd, create_temp_repo, git_commit_all_with_author, sample_issue_and_diff,
    write_file, write_issue_and_diff_files,
};

#[test]
fn rank_files_smoke_diff_symbol_and_filtering() {
    let repo = create_temp_repo();

    write_file(
        repo.path(),
        "src/relevant.rs",
        r#"
pub fn parse_ticket_id(raw: &str) -> String {
    raw.trim().to_string()
}
"#,
    );
    write_file(repo.path(), "src/irrelevant.rs", "pub fn noop() {}\n");
    write_file(repo.path(), "assets/logo.png", "not-an-image");
    write_file(repo.path(), "data/binary.txt", b"abc\0def");

    let (issue_text, diff_text) = sample_issue_and_diff(
        "Fix parse_ticket_id ranking regression and symbol overlap behavior",
        &["src/relevant.rs"],
    );

    let (scores, _issue_terms, _diff_terms) =
        rank_files(repo.path(), &issue_text, &diff_text).expect("rank_files should succeed");

    let relevant = scores
        .iter()
        .find(|score| score.path == "src/relevant.rs")
        .expect("relevant file should be ranked");

    assert!(
        relevant
            .reasons
            .iter()
            .any(|reason| reason == "file appears in diff headers"),
        "expected diff-header reason, got: {:?}",
        relevant.reasons
    );
    assert!(
        relevant
            .reasons
            .iter()
            .any(|reason| reason.starts_with("symbol overlap:")),
        "expected symbol overlap reason, got: {:?}",
        relevant.reasons
    );
    assert!(
        relevant
            .reasons
            .iter()
            .any(|reason| reason.starts_with("issue overlap:")),
        "expected issue overlap reason, got: {:?}",
        relevant.reasons
    );
    assert!(
        relevant.issue_score > 0.0,
        "expected positive issue-score term overlap, got: {}",
        relevant.issue_score
    );
    assert!(
        relevant.symbol_score > 0.0,
        "expected positive symbol overlap score, got: {}",
        relevant.symbol_score
    );
    assert!(
        relevant.diff_score > 0.0,
        "expected positive diff score from diff/header overlap, got: {}",
        relevant.diff_score
    );

    assert!(
        !scores.iter().any(|score| score.path == "assets/logo.png"),
        "ignored extension file should not be ranked"
    );
    assert!(
        !scores.iter().any(|score| score.path == "data/binary.txt"),
        "binary file should not be ranked"
    );
}

#[test]
fn rank_cli_smoke_outputs_ranked_json() {
    let repo = create_temp_repo();

    write_file(
        repo.path(),
        "src/relevant.rs",
        r#"
pub fn parse_ticket_id(raw: &str) -> String {
    raw.trim().to_string()
}
"#,
    );
    write_file(repo.path(), "assets/logo.png", "not-an-image");
    write_file(repo.path(), "data/binary.txt", b"abc\0def");
    git_commit_all_with_author(repo.path(), "Test User", "test@example.com", "seed repo");

    let (issue_text, diff_text) = sample_issue_and_diff(
        "Fix parse_ticket_id ranking regression and symbol overlap behavior",
        &["src/relevant.rs"],
    );
    let (issue_path, diff_path) = write_issue_and_diff_files(repo.path(), &issue_text, &diff_text);

    let output = cli_cmd()
        .args([
            "rank",
            "--repo",
            repo.path().to_str().expect("repo path should be utf-8"),
            "--issue",
            issue_path.to_str().expect("issue path should be utf-8"),
            "--diff",
            diff_path.to_str().expect("diff path should be utf-8"),
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let payload: Value = serde_json::from_slice(&output).expect("rank output should be valid json");
    let repo_field = payload
        .get("repo")
        .and_then(Value::as_str)
        .expect("repo field should be present and string");
    assert_eq!(repo_field, repo.path().to_string_lossy());

    let files = payload
        .get("files")
        .and_then(Value::as_array)
        .expect("files field should be an array");
    assert!(!files.is_empty(), "files array should not be empty");
    let relevant = files
        .iter()
        .find(|entry| entry.get("path").and_then(Value::as_str) == Some("src/relevant.rs"))
        .expect("rank output should include src/relevant.rs");
    assert!(relevant.get("total_score").and_then(Value::as_f64).is_some());
    assert!(relevant.get("reasons").and_then(Value::as_array).is_some());
    assert!(payload.get("issue_terms").and_then(Value::as_array).is_some());
    assert!(payload.get("diff_terms").and_then(Value::as_array).is_some());
}
