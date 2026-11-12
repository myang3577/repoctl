//! `repoctl hook install` on temporary Git repositories.

use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

type TestResult = Result<(), Box<dyn Error>>;

const HOOK: &str = "#!/bin/sh\nexec repoctl check --staged\n";

fn git(root: &Path, args: &[&str]) -> TestResult {
    assert!(
        Command::new("git")
            .args(args)
            .current_dir(root)
            .status()?
            .success(),
        "git {args:?}"
    );
    Ok(())
}

fn install(directory: &Path) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_repoctl"))
        .args(["hook", "install"])
        .current_dir(directory)
        .output()
}

fn repository() -> Result<tempfile::TempDir, Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    git(dir.path(), &["init", "-q"])?;
    Ok(dir)
}

#[test]
fn a_new_hook_is_written_and_executable() -> TestResult {
    let dir = repository()?;
    // A new repository can have no hooks directory.
    let hooks = dir.path().join(".git/hooks");
    fs::remove_dir_all(&hooks)?;
    let output = install(dir.path())?;
    assert_eq!(output.status.code(), Some(0));
    let path = hooks.join("pre-commit");
    assert_eq!(fs::read_to_string(&path)?, HOOK);
    #[cfg(unix)]
    assert_eq!(
        std::os::unix::fs::PermissionsExt::mode(&fs::metadata(&path)?.permissions()) & 0o777,
        0o755
    );
    assert!(String::from_utf8_lossy(&output.stdout).starts_with("Installed"));
    Ok(())
}

#[test]
fn the_same_hook_is_not_changed() -> TestResult {
    let dir = repository()?;
    assert_eq!(install(dir.path())?.status.code(), Some(0));
    let output = install(dir.path())?;
    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).contains("already installed"));
    Ok(())
}

#[test]
fn another_hook_is_an_error_and_stays() -> TestResult {
    let dir = repository()?;
    let path = dir.path().join(".git/hooks/pre-commit");
    fs::create_dir_all(dir.path().join(".git/hooks"))?;
    fs::write(&path, "#!/bin/sh\necho mine\n")?;
    let output = install(dir.path())?;
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("different hook"));
    assert_eq!(fs::read_to_string(&path)?, "#!/bin/sh\necho mine\n");
    Ok(())
}

#[test]
fn outside_a_repository_is_an_error() -> TestResult {
    let dir = tempfile::tempdir()?;
    assert_eq!(install(dir.path())?.status.code(), Some(2));
    Ok(())
}

#[test]
fn a_worktree_uses_the_hooks_of_the_main_repository() -> TestResult {
    let dir = repository()?;
    git(dir.path(), &["config", "user.email", "a@b.c"])?;
    git(dir.path(), &["config", "user.name", "a"])?;
    git(
        dir.path(),
        &["commit", "-q", "--allow-empty", "-m", "first"],
    )?;
    let other = tempfile::tempdir()?;
    let tree = other.path().join("tree");
    git(
        dir.path(),
        &["worktree", "add", "-q", &tree.to_string_lossy()],
    )?;
    assert_eq!(install(&tree)?.status.code(), Some(0));
    assert_eq!(
        fs::read_to_string(dir.path().join(".git/hooks/pre-commit"))?,
        HOOK
    );
    Ok(())
}

#[test]
fn core_hooks_path_is_used() -> TestResult {
    let dir = repository()?;
    let hooks = tempfile::tempdir()?;
    git(
        dir.path(),
        &["config", "core.hooksPath", &hooks.path().to_string_lossy()],
    )?;
    assert_eq!(install(dir.path())?.status.code(), Some(0));
    assert_eq!(fs::read_to_string(hooks.path().join("pre-commit"))?, HOOK);
    assert!(!dir.path().join(".git/hooks/pre-commit").exists());
    Ok(())
}

#[test]
fn a_subdirectory_writes_to_the_repository_hooks() -> TestResult {
    let dir = repository()?;
    fs::create_dir(dir.path().join("sub"))?;
    assert_eq!(install(&dir.path().join("sub"))?.status.code(), Some(0));
    assert_eq!(
        fs::read_to_string(dir.path().join(".git/hooks/pre-commit"))?,
        HOOK
    );
    Ok(())
}
