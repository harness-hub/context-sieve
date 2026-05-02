mod support;

use context_sieve::relevance::rank_files;

use support::{create_temp_repo, sample_issue_and_diff, write_file};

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
        !scores.iter().any(|score| score.path == "assets/logo.png"),
        "ignored extension file should not be ranked"
    );
    assert!(
        !scores.iter().any(|score| score.path == "data/binary.txt"),
        "binary file should not be ranked"
    );
}
