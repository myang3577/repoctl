use std::path::Path;

use super::{Commits, commits, git};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn run(root: &Path, args: &[&str]) -> TestResult {
    git::run(root, args, &[])?;
    Ok(())
}

fn commit(root: &Path) -> TestResult {
    run(
        root,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "a",
        ],
    )
}

/// A repository with one commit on `main` and a bare `origin` that has it.
fn with_origin() -> Result<(tempfile::TempDir, tempfile::TempDir), Box<dyn std::error::Error>> {
    let origin = tempfile::tempdir()?;
    run(origin.path(), &["init", "-q", "--bare"])?;
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    run(root, &["init", "-q", "-b", "main"])?;
    commit(root)?;
    let url = origin.path().to_string_lossy();
    run(root, &["remote", "add", "origin", &url])?;
    run(root, &["push", "-q", "origin", "main"])?;
    run(root, &["remote", "set-head", "origin", "main"])?;
    Ok((dir, origin))
}

#[test]
fn without_a_remote_it_is_all_commits() -> TestResult {
    let dir = tempfile::tempdir()?;
    run(dir.path(), &["init", "-q"])?;
    assert_eq!(commits(dir.path())?, Commits::All);
    Ok(())
}

#[test]
fn a_remote_without_a_head_ref_is_all_commits() -> TestResult {
    let (dir, _origin) = with_origin()?;
    run(dir.path(), &["remote", "set-head", "origin", "--delete"])?;
    assert_eq!(commits(dir.path())?, Commits::All);
    Ok(())
}

#[test]
fn at_the_default_branch_there_are_no_commits() -> TestResult {
    let (dir, _origin) = with_origin()?;
    assert_eq!(commits(dir.path())?, Commits::Empty);
    Ok(())
}

#[test]
fn new_commits_start_after_the_merge_base() -> TestResult {
    let (dir, _origin) = with_origin()?;
    let root = dir.path();
    let base = String::from_utf8(git::run(root, &["rev-parse", "HEAD"], &[])?)?;
    run(root, &["checkout", "-q", "-b", "feature"])?;
    commit(root)?;
    assert_eq!(commits(root)?, Commits::Since(base.trim().to_owned()));
    Ok(())
}
