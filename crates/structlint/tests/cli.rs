//! Command-line tests: exit status and output format.

use std::error::Error;
use std::fs;
use std::process::{Command, Output};

use structlint::Rule;

type TestResult = Result<(), Box<dyn Error>>;

fn structlint(args: &[&str], directory: &std::path::Path) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_structlint"))
        .args(args)
        .current_dir(directory)
        .output()
}

#[test]
fn clean_tree_exits_zero() -> TestResult {
    let root = tempfile::tempdir()?;
    fs::write(root.path().join("a.rs"), "fn a() {}\n")?;
    let output = structlint(&[], root.path())?;
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, b"");
    Ok(())
}

#[test]
fn problems_exit_one_and_print_locations() -> TestResult {
    let root = tempfile::tempdir()?;
    fs::write(root.path().join("a.py"), "# a\n# b\n# c\n# d\nx = 1\n")?;
    let output = structlint(&["a.py"], root.path())?;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(output.stdout)?,
        format!(
            "a.py:1: comment-block: comment block has 4 lines (limit 3)\n\
             help: comment-block: {}\n",
            Rule::CommentBlock.help()
        )
    );
    Ok(())
}

#[test]
fn unknown_options_exit_two() -> TestResult {
    let root = tempfile::tempdir()?;
    let output = structlint(&["--fix"], root.path())?;
    assert_eq!(output.status.code(), Some(2));
    Ok(())
}

#[test]
fn missing_paths_exit_two() -> TestResult {
    let root = tempfile::tempdir()?;
    let output = structlint(&["missing"], root.path())?;
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8(output.stderr)?.starts_with("structlint: cannot walk path"));
    Ok(())
}

#[test]
fn files_that_are_not_utf8_exit_two() -> TestResult {
    let root = tempfile::tempdir()?;
    fs::write(root.path().join("a.rs"), [0xff, 0xfe])?;
    let output = structlint(&[], root.path())?;
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8(output.stderr)?.starts_with("structlint: cannot read"));
    Ok(())
}

#[test]
fn directory_problems_print_without_a_line() -> TestResult {
    let root = tempfile::tempdir()?;
    for i in 0..16 {
        fs::write(root.path().join(format!("m{i}.py")), "x = 1\n")?;
    }
    let output = structlint(&["."], root.path())?;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(output.stdout)?,
        format!(
            ".: directory-size: directory has 16 entries (limit 15)\n\
             help: directory-size: {}\n",
            Rule::DirectorySize.help()
        )
    );
    Ok(())
}

#[test]
fn help_and_version_exit_zero() -> TestResult {
    let root = tempfile::tempdir()?;
    let help = structlint(&["--help"], root.path())?;
    assert_eq!(help.status.code(), Some(0));
    assert!(String::from_utf8(help.stdout)?.starts_with("Usage: structlint"));
    let version = structlint(&["--version"], root.path())?;
    assert_eq!(version.status.code(), Some(0));
    assert!(String::from_utf8(version.stdout)?.starts_with("structlint "));
    Ok(())
}

#[test]
fn help_prints_one_time_per_rule() -> TestResult {
    let root = tempfile::tempdir()?;
    let block = "# a\n# b\n# c\n# d\nx = 1\n";
    fs::write(root.path().join("a.py"), format!("{block}\n{block}"))?;
    let output = structlint(&[], root.path())?;
    let stdout = String::from_utf8(output.stdout)?;
    assert_eq!(stdout.matches("comment-block: comment block").count(), 2);
    assert_eq!(stdout.matches("help: ").count(), 1);
    Ok(())
}
