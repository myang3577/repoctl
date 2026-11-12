use std::fs;
use std::path::Path;
use std::process::Command;

use crate::exceptions::Exceptions;
use crate::tools::{BuiltIn, Config, Source, Tool};

use super::{check, fix, list_all, list_selected, run};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A tool that runs in process, so that the tests need no mise.
const DEMO: Tool = Tool {
    name: "demo",
    source: Source::BuiltIn(BuiltIn::Structlint),
    globs: &["**/*.py"],
    check: &[],
    fix: None,
    config: Some(Config {
        content: "# repoctl generates this file.\n",
        path: "demo.toml",
        flag: "--config",
    }),
    others: &["demo.toml", "pyproject.toml:tool.demo"],
    rule_keys: &[],
};

fn repository(files: &[(&str, &str)]) -> Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    assert!(
        Command::new("git")
            .args(["init", "-q"])
            .current_dir(dir.path())
            .status()?
            .success()
    );
    for (name, text) in files {
        let path = dir.path().join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, text)?;
    }
    Ok(dir)
}

fn checked(root: &Path, tools: &[Tool]) -> Result<(bool, String), Box<dyn std::error::Error>> {
    let mut out = Vec::new();
    let failed = check(tools, root, false, &mut out).map_err(|e| e.to_string())?;
    Ok((failed, String::from_utf8(out)?))
}

#[test]
fn no_selected_tool_prints_nothing() -> TestResult {
    let dir = repository(&[("a.txt", "")])?;
    assert_eq!(checked(dir.path(), &[DEMO])?, (false, String::new()));
    Ok(())
}

#[test]
fn a_missing_config_file_fails_and_the_tools_still_run() -> TestResult {
    let dir = repository(&[("a.py", "x = 1\n")])?;
    let (failed, text) = checked(dir.path(), &[DEMO])?;
    assert!(failed);
    assert!(
        text.starts_with("== repoctl\ndemo.toml is missing."),
        "{text}"
    );
    assert!(text.ends_with("demo: passed\nrepoctl: failed\n"), "{text}");
    Ok(())
}

#[test]
fn a_failed_tool_fails_the_check() -> TestResult {
    let dir = repository(&[
        ("a.py", "# 1\n# 2\n# 3\n# 4\nx = 1\n"),
        ("demo.toml", "# repoctl generates this file.\n"),
    ])?;
    let (failed, text) = checked(dir.path(), &[DEMO])?;
    assert!(failed);
    assert!(
        text.starts_with("== demo (1 files)\na.py:1: comment-block"),
        "{text}"
    );
    assert!(text.ends_with("demo: failed\n"), "{text}");
    Ok(())
}

#[test]
fn another_config_file_fails_the_check() -> TestResult {
    let dir = repository(&[
        ("a.py", "x = 1\n"),
        ("demo.toml", "# repoctl generates this file.\n"),
        ("sub/demo.toml", ""),
        ("pyproject.toml", "[tool.demo]\n"),
    ])?;
    let (failed, text) = checked(dir.path(), &[DEMO])?;
    assert!(failed);
    assert_eq!(
        text.matches("is a config file of demo").count(),
        1,
        "{text}"
    );
    assert_eq!(
        text.matches("has the table `tool.demo`").count(),
        1,
        "{text}"
    );
    Ok(())
}

#[test]
fn fix_writes_the_config_and_then_checks() -> TestResult {
    let dir = repository(&[("a.py", "x = 1\n")])?;
    let mut out = Vec::new();
    let failed = fix(&[DEMO], dir.path(), &mut out).map_err(|e| e.to_string())?;
    assert!(!failed);
    assert_eq!(String::from_utf8(out)?, "demo: passed\n");
    assert_eq!(
        fs::read_to_string(dir.path().join("demo.toml"))?,
        "# repoctl generates this file.\n"
    );
    Ok(())
}

#[test]
fn outside_a_repository_is_an_error() -> TestResult {
    let dir = tempfile::tempdir()?;
    assert!(check(&[DEMO], dir.path(), false, &mut Vec::new()).is_err());
    Ok(())
}

#[test]
fn tools_lists_the_selected_tools() -> TestResult {
    let files = ["a.py", "b.txt"].map(Into::into);
    let mut out = Vec::new();
    list_selected(&[DEMO], &files, &Exceptions::default(), &mut out).map_err(|e| e.to_string())?;
    assert_eq!(
        String::from_utf8(out)?,
        "demo: built in, 1 files (**/*.py)\n"
    );
    Ok(())
}

#[test]
fn tools_all_lists_each_table_entry() -> TestResult {
    let mut out = Vec::new();
    list_all(crate::tools::TOOLS, &mut out).map_err(|e| e.to_string())?;
    let text = String::from_utf8(out)?;
    assert!(text.starts_with("structlint\nruff ruff "), "{text}");
    Ok(())
}

#[test]
fn help_and_version_print_and_succeed() -> TestResult {
    for (arg, start) in [("--help", "Usage: repoctl"), ("--version", "repoctl 0.1.0")] {
        let mut out = Vec::new();
        run(&[arg.to_owned()], &mut out).map_err(|e| e.to_string())?;
        assert!(String::from_utf8(out)?.starts_with(start));
    }
    Ok(())
}
