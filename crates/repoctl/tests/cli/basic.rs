use std::process::Command;

use super::common::{RUST_PIN, TestResult, check, git, repoctl, repository, settled, text, write};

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
fn a_repository_without_files_exits_zero_and_prints_nothing() -> TestResult {
    let dir = repository(&[])?;
    let output = repoctl(dir.path(), &["check"])?;
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout.len(), 0);
    assert_eq!(output.stderr.len(), 0);
    Ok(())
}

#[test]
fn structlint_problems_exit_one_under_a_header() -> TestResult {
    let dir = settled(&[("mise.toml", RUST_PIN), ("a.rs", "fn a() {}\n")])?;
    write(
        dir.path(),
        &[("a.rs", "// 1\n// 2\n// 3\n// 4\nfn a() {}\n")],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(
        out.contains("== structlint (1 files)\na.rs:1: comment-block: comment block has 4 lines"),
        "{out}"
    );
    assert!(out.contains("structlint: failed\n"), "{out}");
    Ok(())
}

#[test]
fn tools_lists_the_selected_tools_the_languages_and_all_tools() -> TestResult {
    let dir = repository(&[("a.rs", "fn a() {}\n"), ("b.md", "# B\n")])?;
    let selected = text(&repoctl(dir.path(), &["tools"])?.stdout);
    assert!(
        selected.starts_with("rustfmt: project, 1 files (**/*.rs)\n"),
        "{selected}"
    );
    assert!(
        selected.contains("\nstructlint: built in, 1 files (**/*.rs)\n"),
        "{selected}"
    );
    assert!(selected.contains("\nRust: lint: clippy\n"), "{selected}");
    assert!(
        selected.contains("\nMarkdown: lint: markdownlint-cli2\n"),
        "{selected}"
    );
    assert!(!selected.contains("clippy:"), "no Cargo root: {selected}");
    let all = text(&repoctl(dir.path(), &["tools", "--all"])?.stdout);
    assert!(
        all.starts_with("rustfmt project\noxfmt aqua:oxc-project/oxc/oxfmt 0.78.0\n"),
        "{all}"
    );
    assert!(all.contains("\nmarkdownlint-cli2:node node "), "{all}");
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_missing_mise_exits_two_with_the_install_command() -> TestResult {
    let dir = repository(&[("a.md", "# A\n")])?;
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

#[test]
fn staged_runs_only_the_staged_files() -> TestResult {
    let dir = settled(&[("mise.toml", RUST_PIN), ("a.md", "# A\n")])?;
    write(dir.path(), &[("b.md", "# B\n")])?;
    git(dir.path(), &["add", "."])?;
    let output = repoctl(dir.path(), &["check", "--staged"])?;
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stdout));
    Ok(())
}
