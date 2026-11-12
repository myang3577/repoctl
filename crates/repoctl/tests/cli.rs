//! Command-line tests: the binary on temporary Git repositories.

use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

type TestResult = Result<(), Box<dyn Error>>;

fn repository(files: &[(&str, &str)]) -> Result<tempfile::TempDir, Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    git(dir.path(), &["init", "-q"])?;
    for (name, text) in files {
        fs::write(dir.path().join(name), text)?;
    }
    Ok(dir)
}

fn git(root: &Path, args: &[&str]) -> TestResult {
    assert!(
        Command::new("git")
            .args(args)
            .current_dir(root)
            .status()?
            .success()
    );
    Ok(())
}

fn repoctl(root: &Path, args: &[&str]) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_repoctl"))
        .args(args)
        .current_dir(root)
        .output()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n")
}

#[test]
fn help_and_version_exit_zero() -> TestResult {
    let dir = tempfile::tempdir()?;
    let help = repoctl(dir.path(), &["--help"])?;
    assert_eq!(help.status.code(), Some(0));
    assert!(text(&help.stdout).starts_with("Usage: repoctl"));
    let version = repoctl(dir.path(), &["--version"])?;
    assert_eq!(version.status.code(), Some(0));
    assert!(text(&version.stdout).starts_with("repoctl "));
    Ok(())
}

#[test]
fn an_unknown_command_exits_two_with_the_usage() -> TestResult {
    let dir = tempfile::tempdir()?;
    let output = repoctl(dir.path(), &["lint"])?;
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(output.stdout.len(), 0);
    let error = text(&output.stderr);
    assert!(
        error.starts_with("repoctl: unknown command or option `lint`"),
        "{error}"
    );
    assert!(error.contains("Usage: repoctl"));
    Ok(())
}

#[test]
fn outside_a_repository_exits_two() -> TestResult {
    let dir = tempfile::tempdir()?;
    let output = Command::new(env!("CARGO_BIN_EXE_repoctl"))
        .arg("check")
        .current_dir(dir.path())
        .env(
            "GIT_CEILING_DIRECTORIES",
            dir.path().parent().unwrap_or(dir.path()),
        )
        .output()?;
    assert_eq!(output.status.code(), Some(2));
    assert!(text(&output.stderr).starts_with("repoctl: `git rev-parse --show-toplevel` failed"));
    Ok(())
}

#[test]
fn a_repository_without_matching_files_exits_zero_and_prints_nothing() -> TestResult {
    let dir = repository(&[("notes.txt", "text\n")])?;
    let output = repoctl(dir.path(), &["check"])?;
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout.len(), 0);
    assert_eq!(output.stderr.len(), 0);
    Ok(())
}

#[test]
fn structlint_passes_on_a_clean_file() -> TestResult {
    let dir = repository(&[("a.rs", "fn a() {}\n")])?;
    let output = repoctl(dir.path(), &["check"])?;
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "structlint: passed\n");
    Ok(())
}

#[test]
fn structlint_problems_exit_one_under_a_header() -> TestResult {
    let dir = repository(&[("a.rs", "// 1\n// 2\n// 3\n// 4\nfn a() {}\n")])?;
    let output = repoctl(dir.path(), &["check"])?;
    assert_eq!(output.status.code(), Some(1));
    let out = text(&output.stdout);
    assert!(
        out.starts_with(
            "== structlint (1 files)\na.rs:1: comment-block: comment block has 4 lines"
        ),
        "{out}"
    );
    assert!(
        out.ends_with("structlint: 1 problems\nstructlint: failed\n"),
        "{out}"
    );
    Ok(())
}

#[test]
fn tools_lists_the_selected_tools_and_all_tools() -> TestResult {
    let dir = repository(&[("a.rs", "fn a() {}\n")])?;
    let selected = repoctl(dir.path(), &["tools"])?;
    assert_eq!(
        text(&selected.stdout),
        "structlint: built in, 1 files (**/*.rs)\n"
    );
    let all = repoctl(dir.path(), &["tools", "--all"])?;
    assert_eq!(text(&all.stdout), "structlint\nruff ruff 0.17.4\n");
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_missing_mise_exits_two_with_the_install_command() -> TestResult {
    let dir = repository(&[("a.py", "x = 1\n")])?;
    let bin = tempfile::tempdir()?;
    let git_path = String::from_utf8(Command::new("which").arg("git").output()?.stdout)?;
    std::os::unix::fs::symlink(git_path.trim(), bin.path().join("git"))?;
    let output = Command::new(env!("CARGO_BIN_EXE_repoctl"))
        .arg("check")
        .current_dir(dir.path())
        .env("PATH", bin.path())
        .output()?;
    assert_eq!(output.status.code(), Some(2));
    let error = text(&output.stderr);
    assert!(error.contains("curl https://mise.run | sh"), "{error}");
    Ok(())
}
