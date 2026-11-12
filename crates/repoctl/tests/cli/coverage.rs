use super::common::{TestResult, git, repoctl, repository, text, write};

#[test]
fn a_file_that_no_language_covers_exits_two_with_the_list_and_the_fix() -> TestResult {
    let dir = repository(&[
        ("a.py", "x = 1\n"),
        ("b.md", "# B\n"),
        ("data.csv", "a,b\n"),
    ])?;
    let output = repoctl(dir.path(), &["check"])?;
    assert_eq!(output.status.code(), Some(2));
    let error = text(&output.stderr);
    assert!(
        error.contains("no language of repoctl covers these files"),
        "{error}"
    );
    assert!(error.contains("repoctl:   a.py\n"), "{error}");
    assert!(!error.contains("b.md"), "{error}");
    assert!(!error.contains("data.csv"), "{error}");
    assert!(error.contains("`.gitattributes`"), "{error}");
    assert_eq!(output.stdout.len(), 0);
    Ok(())
}

#[test]
fn a_file_that_is_marked_as_generated_is_not_checked() -> TestResult {
    let dir = repository(&[
        ("a.py", "x = 1\n"),
        (".gitattributes", "a.py linguist-generated\n"),
    ])?;
    let output = repoctl(dir.path(), &["tools"])?;
    assert_eq!(output.status.code(), Some(0));
    assert!(!text(&output.stdout).contains("a.py"));
    let checked = repoctl(dir.path(), &["check"])?;
    assert!(
        !text(&checked.stderr).contains("no language"),
        "{}",
        text(&checked.stderr)
    );
    Ok(())
}

#[test]
fn with_staged_only_the_staged_files_are_checked() -> TestResult {
    let dir = repository(&[("a.py", "x = 1\n"), ("b.txt", "text\n")])?;
    git(dir.path(), &["add", "b.txt"])?;
    let output = repoctl(dir.path(), &["check", "--staged"])?;
    assert!(
        !text(&output.stderr).contains("no language"),
        "{}",
        text(&output.stderr)
    );
    write(dir.path(), &[("c.py", "y = 2\n")])?;
    git(dir.path(), &["add", "c.py"])?;
    let output = repoctl(dir.path(), &["check", "--staged"])?;
    assert_eq!(output.status.code(), Some(2));
    let error = text(&output.stderr);
    assert!(error.contains("repoctl:   c.py\n"), "{error}");
    assert!(!error.contains("a.py"), "{error}");
    Ok(())
}
