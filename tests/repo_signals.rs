mod support;

use context_sieve::relevance::rank_files;
use context_sieve::repo_signals::apply_git_signals;

use support::{
    create_temp_repo, git_commit_all_with_author, run_git, sample_issue_and_diff, write_file,
};

fn has_reason_prefix(reasons: &[String], prefix: &str) -> bool {
    reasons.iter().any(|reason| reason.starts_with(prefix))
}

#[test]
fn apply_git_signals_smoke_changed_churn_and_ownership() {
    let repo = create_temp_repo();

    write_file(repo.path(), "src/distributed.txt", "alpha_signal\n");
    write_file(
        repo.path(),
        "src/concentrated.txt",
        "line1\nline2\nline3\nline4\nline5\nline6\nline7\nline8\nline9\nline10\n",
    );
    git_commit_all_with_author(repo.path(), "Alice", "alice@example.com", "initial ownership");

    write_file(repo.path(), "src/distributed.txt", "alpha_signal\nbeta_signal\n");
    git_commit_all_with_author(repo.path(), "Bob", "bob@example.com", "add shared ownership");

    write_file(
        repo.path(),
        "src/distributed.txt",
        "alpha_signal\nbeta_signal\ngamma_signal\n",
    );
    git_commit_all_with_author(
        repo.path(),
        "Charlie",
        "charlie@example.com",
        "expand shared ownership",
    );

    write_file(
        repo.path(),
        "src/distributed.txt",
        "alpha_signal\nbeta_signal\ngamma_signal\ndelta_signal\n",
    );

    let mut commit_authors = run_git(repo.path(), &["log", "--format=%an <%ae>"])
        .lines()
        .map(str::to_string)
        .collect::<Vec<_>>();
    commit_authors.sort();
    assert_eq!(
        commit_authors,
        vec![
            "Alice <alice@example.com>",
            "Bob <bob@example.com>",
            "Charlie <charlie@example.com>"
        ],
        "expected hermetic explicit local authors"
    );

    let (issue_text, diff_text) = sample_issue_and_diff(
        "Investigate ownership and churn signals for distributed and concentrated files",
        &["src/distributed.txt", "src/concentrated.txt"],
    );

    let (mut scores, _, _) =
        rank_files(repo.path(), &issue_text, &diff_text).expect("rank_files should succeed");
    let distributed_pre_index = scores
        .iter()
        .position(|score| score.path == "src/distributed.txt")
        .expect("distributed file should be ranked before git signals");
    let distributed_pre_total = scores
        .iter()
        .find(|score| score.path == "src/distributed.txt")
        .expect("distributed file should be present before git signals")
        .total_score;

    apply_git_signals(repo.path(), &mut scores).expect("apply_git_signals should succeed");

    let distributed = scores
        .iter()
        .find(|score| score.path == "src/distributed.txt")
        .expect("distributed file should be present");
    let concentrated = scores
        .iter()
        .find(|score| score.path == "src/concentrated.txt")
        .expect("concentrated file should be present");

    let changed_reason_count = distributed
        .reasons
        .iter()
        .filter(|reason| reason.as_str() == "git signal: file currently changed")
        .count();
    assert!(
        changed_reason_count == 1,
        "expected changed-file reason, got: {:?}",
        distributed.reasons
    );
    let churn_reason = distributed
        .reasons
        .iter()
        .find(|reason| reason.starts_with("git signal: recent churn "))
        .expect("expected churn reason for distributed file");
    assert!(
        churn_reason.contains("3 commits"),
        "expected churn reason to report 3 commits, got: {churn_reason}"
    );
    assert!(
        has_reason_prefix(&distributed.reasons, "git signal: ownership distributed ("),
        "expected distributed ownership reason, got: {:?}",
        distributed.reasons
    );
    assert!(
        has_reason_prefix(&concentrated.reasons, "git signal: ownership concentrated ("),
        "expected concentrated ownership reason, got: {:?}",
        concentrated.reasons
    );

    assert!(
        distributed.git_score > 0.0,
        "changed file should receive positive git score"
    );
    assert!(
        distributed.total_score >= distributed_pre_total + 8.0,
        "changed-file boost should materially increase total score"
    );

    let distributed_post_index = scores
        .iter()
        .position(|score| score.path == "src/distributed.txt")
        .expect("distributed file should be ranked");
    let concentrated_post_index = scores
        .iter()
        .position(|score| score.path == "src/concentrated.txt")
        .expect("concentrated file should be ranked");
    assert!(
        distributed_post_index < distributed_pre_index,
        "expected changed file to improve ranking, pre={distributed_pre_index}, post={distributed_post_index}, scores={:?}",
        scores
            .iter()
            .map(|s| (&s.path, s.total_score, s.git_score))
            .collect::<Vec<_>>()
    );
    assert!(
        distributed_post_index < concentrated_post_index,
        "expected changed file to outrank concentrated file after git signals, scores={:?}",
        scores
            .iter()
            .map(|s| (&s.path, s.total_score, s.git_score))
            .collect::<Vec<_>>()
    );
    assert!(
        distributed_post_index <= 1,
        "changed file should rank near top, index={distributed_post_index}, scores={:?}",
        scores
            .iter()
            .map(|s| (&s.path, s.total_score, s.git_score))
            .collect::<Vec<_>>()
    );
}
