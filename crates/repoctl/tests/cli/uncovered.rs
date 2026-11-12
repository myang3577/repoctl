use std::process::Output;

use super::common::{TestResult, git, repoctl, settled, text, write};

const CLEAN: &str = "# Title\n\nText.\n";

/// Asserts that the run passed and has no message about the file `notes.xyz`.
fn assert_skipped(output: &Output) {
    let (out, error) = (text(&output.stdout), text(&output.stderr));
    assert_eq!(output.status.code(), Some(0), "{out}{error}");
    assert!(!out.contains("notes.xyz") && !error.contains("notes.xyz"));
    assert!(!error.contains("no language"), "{error}");
}

#[test]
fn a_file_that_no_language_covers_is_skipped_with_no_message() -> TestResult {
    let dir = settled(&[("a.md", CLEAN), ("notes.xyz", "x = 1\n")])?;
    assert_skipped(&repoctl(dir.path(), &["check"])?);
    Ok(())
}

#[test]
fn with_staged_a_file_that_no_language_covers_is_skipped_with_no_message() -> TestResult {
    let dir = settled(&[("a.md", CLEAN)])?;
    write(dir.path(), &[("notes.xyz", "x = 1\n")])?;
    git(dir.path(), &["add", "notes.xyz"])?;
    assert_skipped(&repoctl(dir.path(), &["check", "--staged"])?);
    Ok(())
}

#[test]
fn a_file_that_is_marked_as_generated_is_not_checked() -> TestResult {
    let dir = settled(&[
        ("a.sh", "x = 1\n"),
        (".gitattributes", "a.sh linguist-generated\n"),
    ])?;
    let output = repoctl(dir.path(), &["tools"])?;
    assert_eq!(output.status.code(), Some(0));
    assert!(!text(&output.stdout).contains("a.sh"));
    Ok(())
}
