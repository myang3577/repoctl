//! End to end: the real ruff, installed through mise. The first run needs mise and the
//! network.

use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

type TestResult = Result<(), Box<dyn Error>>;

fn repoctl(root: &Path, args: &[&str]) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_repoctl"))
        .args(args)
        .current_dir(root)
        .output()
}

fn repository(files: &[(&str, &str)]) -> Result<tempfile::TempDir, Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    assert!(
        Command::new("git")
            .args(["init", "-q"])
            .current_dir(dir.path())
            .status()?
            .success()
    );
    for (name, text) in files {
        fs::write(dir.path().join(name), text)?;
    }
    Ok(dir)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n")
}

#[test]
fn a_python_file_that_ruff_rejects_fails_with_native_output() -> TestResult {
    let dir = repository(&[("bad.py", "import os\n")])?;
    assert_eq!(repoctl(dir.path(), &["fix"])?.status.code(), Some(1));
    let output = repoctl(dir.path(), &["check"])?;
    assert_eq!(output.status.code(), Some(1));
    let out = text(&output.stdout);
    assert!(out.contains("== ruff (1 files)\n"), "{out}");
    assert!(out.contains("D100"), "{out}");
    assert!(out.ends_with("structlint: passed\nruff: failed\n"), "{out}");
    Ok(())
}

#[test]
fn fix_writes_the_config_and_a_clean_file_passes() -> TestResult {
    let dir = repository(&[("good.py", "\"\"\"A module.\"\"\"\n")])?;
    let before = repoctl(dir.path(), &["check"])?;
    assert_eq!(before.status.code(), Some(1));
    assert!(text(&before.stdout).contains("== repoctl\nruff.toml is missing."));
    let fixed = repoctl(dir.path(), &["fix"])?;
    assert_eq!(fixed.status.code(), Some(0), "{}", text(&fixed.stdout));
    assert_eq!(
        text(&fixed.stdout),
        "== ruff (1 files)\nAll checks passed!\nstructlint: passed\nruff: passed\n"
    );
    assert!(dir.path().join("ruff.toml").is_file());
    let after = repoctl(dir.path(), &["check"])?;
    assert_eq!(after.status.code(), Some(0));
    Ok(())
}

#[test]
fn a_changed_config_file_fails_the_check() -> TestResult {
    let dir = repository(&[("good.py", "\"\"\"A module.\"\"\"\n")])?;
    assert_eq!(repoctl(dir.path(), &["fix"])?.status.code(), Some(0));
    fs::write(dir.path().join("ruff.toml"), "line-length = 200\n")?;
    let output = repoctl(dir.path(), &["check"])?;
    assert_eq!(output.status.code(), Some(1));
    assert!(text(&output.stdout).contains("ruff.toml differs from the generated file of ruff."));
    Ok(())
}

#[test]
fn a_nested_ruff_config_fails_and_does_not_change_the_settings() -> TestResult {
    let dir = repository(&[("good.py", "\"\"\"A module.\"\"\"\n")])?;
    assert_eq!(repoctl(dir.path(), &["fix"])?.status.code(), Some(0));
    fs::create_dir(dir.path().join("sub"))?;
    fs::write(dir.path().join("sub/ruff.toml"), "line-length = 300\n")?;
    fs::write(
        dir.path().join("sub/long.py"),
        format!("# {}\n", "word ".repeat(30)),
    )?;
    let output = repoctl(dir.path(), &["check"])?;
    let out = text(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{out}");
    assert!(
        out.contains("sub/ruff.toml is a config file of ruff."),
        "{out}"
    );
    assert!(out.contains("E501"), "{out}");
    Ok(())
}

#[test]
fn fix_applies_the_fixes_of_ruff() -> TestResult {
    let dir = repository(&[("a.py", "\"\"\"A module.\"\"\"\n\nimport os\n")])?;
    repoctl(dir.path(), &["fix"])?;
    assert!(!fs::read_to_string(dir.path().join("a.py"))?.contains("import"));
    Ok(())
}
