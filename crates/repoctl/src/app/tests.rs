use std::fs;
use std::path::Path;
use std::process::Command;

use crate::exceptions::Exceptions;
use crate::tools::Tool;
use crate::tools::fixtures::{BASE, config};

use super::{check, fix, list_all, list_selected, run};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A tool that runs in process, so that the tests need no mise.
const DEMO: Tool = Tool {
    globs: &["**/*.py"],
    config: Some(config("# repoctl generates this file.\n")),
    others: &["demo.toml", "pyproject.toml:tool.demo"],
    rule_keys: &["extra.banned"],
    ..BASE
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

fn staged_check(root: &Path) -> Result<(bool, String), Box<dyn std::error::Error>> {
    let mut out = Vec::new();
    let failed = check(&[DEMO], root, true, &mut out).map_err(|e| e.to_string())?;
    Ok((failed, String::from_utf8(out)?))
}

/// Asserts that the staged check fails with drift of `demo.toml`.
fn assert_staged_drift(root: &Path) -> TestResult {
    let (failed, text) = staged_check(root)?;
    assert!(failed);
    assert!(text.contains("demo.toml differs"), "{text}");
    Ok(())
}

const BAD: &str = "# 1\n# 2\n# 3\n# 4\nx = 1\n";
const CONFIG: (&str, &str) = ("demo.toml", "# repoctl generates this file.\n");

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

/// The lines of `tools` for a repository with a Python file.
const PYTHON_CATEGORIES: &str = "Python: format: ruff-format\n\
                                 Python: lint: ruff\n\
                                 Python: type check: ty\n\
                                 Python: dead code: vulture\n\
                                 Python: unused dependencies: deptry\n\
                                 Python: dependency audit: osv-scanner\n\
                                 Python: structure: structlint\n";

/// The categories of TOML, which the exception file `repoctl.toml` selects.
const TOML_CATEGORIES: &str = "TOML: format: oxfmt\n\
                               TOML: lint: tombi\n\
                               TOML: type check: tombi\n\
                               TOML: dead code: not applicable (the files hold data, not code)\n\
                               TOML: unused dependencies: not applicable (the files declare no \
                               dependencies of their own)\n\
                               TOML: dependency audit: not applicable (the files declare no \
                               dependencies of their own)\n\
                               TOML: structure: not applicable (structlint checks source code \
                               only)\n";

#[test]
fn tools_lists_the_selected_tools() -> TestResult {
    let files = ["a.py", "b.txt"].map(Into::into);
    let mut out = Vec::new();
    list_selected(
        &[DEMO],
        Path::new("."),
        &files,
        &Exceptions::default(),
        &mut out,
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(
        String::from_utf8(out)?,
        format!("demo: built in, 1 files (**/*.py)\n{PYTHON_CATEGORIES}")
    );
    Ok(())
}

#[test]
fn tools_all_lists_each_table_entry() -> TestResult {
    let mut out = Vec::new();
    list_all(crate::tools::TOOLS, &mut out).map_err(|e| e.to_string())?;
    let text = String::from_utf8(out)?;
    assert!(
        text.starts_with("rustfmt project\noxfmt aqua:oxc-project/oxc/oxfmt "),
        "{text}"
    );
    assert!(text.contains("\nmarkdownlint-cli2:node node "), "{text}");
    assert!(text.contains("\nstructlint\n"), "{text}");
    Ok(())
}

#[test]
fn help_and_version_print_and_succeed() -> TestResult {
    for (arg, start) in [
        ("--help", "Usage: repoctl"),
        ("--version", concat!("repoctl ", env!("CARGO_PKG_VERSION"))),
    ] {
        let mut out = Vec::new();
        run(&[arg.to_owned()], &mut out).map_err(|e| e.to_string())?;
        assert!(String::from_utf8(out)?.starts_with(start));
    }
    Ok(())
}

#[test]
fn staged_checks_only_the_staged_files() -> TestResult {
    let dir = repository(&[("good.py", "x = 1\n"), ("bad.py", BAD), CONFIG])?;
    git(dir.path(), &["add", "good.py", "demo.toml"])?;
    assert_eq!(
        staged_check(dir.path())?,
        (false, "demo: passed\n".to_owned())
    );
    assert!(checked(dir.path(), &[DEMO])?.0);
    Ok(())
}

#[test]
fn staged_with_nothing_staged_and_no_drift_prints_nothing() -> TestResult {
    let dir = repository(&[("bad.py", BAD), CONFIG])?;
    assert_eq!(staged_check(dir.path())?, (false, String::new()));
    Ok(())
}

#[test]
fn staged_runs_the_drift_check_on_the_full_state() -> TestResult {
    let dir = repository(&[
        ("good.py", "x = 1\n"),
        ("demo.toml", "# repoctl generates this file.\na = 1\n"),
    ])?;
    git(dir.path(), &["add", "good.py"])?;
    assert_staged_drift(dir.path())?;
    Ok(())
}

#[test]
fn staged_structlint_gets_the_full_list_for_directory_limits() -> TestResult {
    let mut files = vec![CONFIG];
    let names: Vec<String> = (0..16).map(|index| format!("sub/f{index}.py")).collect();
    files.extend(names.iter().map(|name| (name.as_str(), "")));
    let dir = repository(&[])?;
    fs::create_dir(dir.path().join("sub"))?;
    for (name, text) in files {
        fs::write(dir.path().join(name), text)?;
    }
    git(dir.path(), &["add", "sub/f0.py", "demo.toml"])?;
    let (failed, text) = staged_check(dir.path())?;
    assert!(failed, "{text}");
    assert!(text.contains("sub"), "{text}");
    Ok(())
}

#[test]
fn staged_with_unstaged_changes_is_an_error() -> TestResult {
    let dir = repository(&[("a.py", "x = 1\n"), CONFIG])?;
    git(dir.path(), &["add", "."])?;
    fs::write(dir.path().join("a.py"), "x = 2\n")?;
    assert!(staged_check(dir.path()).is_err());
    Ok(())
}

fn with_exceptions(text: &str) -> Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    repository(&[
        ("bad.py", BAD),
        ("ok.py", "x = 1\n"),
        CONFIG,
        ("repoctl.toml", text),
    ])
}

#[test]
fn a_skip_removes_the_path_for_the_tool() -> TestResult {
    let dir = with_exceptions("[[skip]]\ntool = \"demo\"\npath = \"bad.py\"\nreason = \"r\"\n")?;
    assert_eq!(
        checked(dir.path(), &[DEMO])?,
        (false, "demo: passed\n".to_owned())
    );
    Ok(())
}

#[test]
fn a_stale_skip_is_an_error() -> TestResult {
    let dir = with_exceptions("[[skip]]\ntool = \"demo\"\npath = \"gone.py\"\nreason = \"r\"\n")?;
    let error = checked(dir.path(), &[DEMO]).err().map(|e| e.to_string());
    assert!(error.is_some_and(|text| text.contains("no file matches")));
    let mut out = Vec::new();
    assert!(list_selected_in(dir.path(), &mut out).is_err());
    Ok(())
}

fn list_selected_in(root: &Path, out: &mut Vec<u8>) -> crate::error::Result<()> {
    let inputs = super::Inputs::load(&[DEMO], root)?;
    list_selected(
        &[DEMO],
        Path::new("."),
        &inputs.files,
        &inputs.exceptions,
        out,
    )
}

#[test]
fn tools_applies_the_skips() -> TestResult {
    let dir = with_exceptions("[[skip]]\ntool = \"demo\"\npath = \"bad.py\"\nreason = \"r\"\n")?;
    let mut out = Vec::new();
    list_selected_in(dir.path(), &mut out).map_err(|e| e.to_string())?;
    assert_eq!(
        String::from_utf8(out)?,
        format!("demo: built in, 1 files (**/*.py)\n{PYTHON_CATEGORIES}{TOML_CATEGORIES}")
    );
    Ok(())
}

#[test]
fn a_rule_changes_the_generated_file_and_the_drift_check() -> TestResult {
    let dir = with_exceptions(
        "[[rules]]\ntool = \"demo\"\nkey = \"extra.banned\"\nvalue = [\"a\"]\nreason = \"r\"\n",
    )?;
    fs::remove_file(dir.path().join("bad.py"))?;
    let (failed, text) = checked(dir.path(), &[DEMO])?;
    assert!(failed);
    assert!(text.contains("demo.toml differs"), "{text}");
    let mut out = Vec::new();
    assert!(!fix(&[DEMO], dir.path(), &mut out).map_err(|e| e.to_string())?);
    let written = fs::read_to_string(dir.path().join("demo.toml"))?;
    assert_eq!(
        written,
        "# repoctl generates this file.\n\n[extra]\nbanned = [\"a\"]\n"
    );
    Ok(())
}

#[test]
fn a_broken_exception_file_is_an_error() -> TestResult {
    let dir = with_exceptions("nope = 1\n")?;
    assert!(checked(dir.path(), &[DEMO]).is_err());
    Ok(())
}

#[test]
fn staging_only_an_edited_generated_config_fails_the_drift_check() -> TestResult {
    let dir = repository(&[
        ("a.py", "x = 1\n"),
        ("demo.toml", "# repoctl generates this file.\nedited = 1\n"),
    ])?;
    git(dir.path(), &["add", "demo.toml"])?;
    let (failed, text) = staged_check(dir.path())?;
    assert!(failed);
    assert!(text.starts_with("== repoctl\ndemo.toml differs"), "{text}");
    assert!(text.ends_with("repoctl: failed\n"), "{text}");
    Ok(())
}

#[test]
fn staging_only_a_new_rule_fails_the_drift_check() -> TestResult {
    let dir = repository(&[("a.py", "x = 1\n"), CONFIG])?;
    git(dir.path(), &["add", "a.py", "demo.toml"])?;
    fs::write(
        dir.path().join("repoctl.toml"),
        "[[rules]]\ntool = \"demo\"\nkey = \"extra.banned\"\nvalue = [\"a\"]\nreason = \"r\"\n",
    )?;
    git(dir.path(), &["add", "repoctl.toml"])?;
    assert_staged_drift(dir.path())?;
    Ok(())
}

#[test]
fn staging_only_another_config_file_fails_the_check() -> TestResult {
    let dir = repository(&[
        ("a.py", "x = 1\n"),
        CONFIG,
        ("pyproject.toml", "[tool.demo]\n"),
    ])?;
    git(dir.path(), &["add", "pyproject.toml"])?;
    let (failed, text) = staged_check(dir.path())?;
    assert!(failed);
    assert!(text.contains("has the table `tool.demo`"), "{text}");
    Ok(())
}
