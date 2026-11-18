//! ruff, ruff-format, ty, vulture, and deptry on Python, each through the real tool. The
//! tests with a project need uv and the network for the environment.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::common::{
    TestResult, check, check_cannot_run, fixed, repoctl, repository, settled, text, write,
};

const CLEAN: &str = "\"\"\"A module.\"\"\"\n\n__all__ = [\"add\"]\n\n\ndef add(left: int, right: int) -> int:\n    \"\"\"Add two numbers.\"\"\"\n    return left + right\n";
const USES_IDNA: &str = "\"\"\"A module.\"\"\"\n\nimport idna\n\n__all__ = [\"idna\"]\n";
const MISE: &str = "[tools]\nuv = \"0.13.7\"\n";
const PYPROJECT: &str = "[project]\nname = \"demo\"\nversion = \"0.1.0\"\nrequires-python = \">=3.12\"\ndependencies = []\n";
const GITIGNORE: &str = ".venv\n";

/// Runs a command of the pinned uv in the directory.
fn uv(directory: &Path, args: &[&str]) -> TestResult {
    let status = Command::new("mise")
        .args(["x", "--", "uv"])
        .args(args)
        .current_dir(directory)
        .env("MISE_TRUSTED_CONFIG_PATHS", std::env::temp_dir())
        .status()?;
    assert!(status.success(), "uv {args:?}");
    Ok(())
}

/// A uv project with `a.py` and the given dependencies line, with `.venv` and `uv.lock`.
fn project(
    dependencies: &str,
    source: &str,
) -> Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    let pyproject = PYPROJECT.replace("dependencies = []", dependencies);
    let dir = repository(&[
        (".gitignore", GITIGNORE),
        ("mise.toml", MISE),
        ("pyproject.toml", &pyproject),
        ("a.py", source),
    ])?;
    uv(dir.path(), &["sync"])?;
    // The fix writes the generated files. The check after it can fail on the source.
    repoctl(dir.path(), &["fix"])?;
    Ok(dir)
}

#[test]
fn ruff_and_ruff_format_share_one_generated_file() -> TestResult {
    let dir = settled(&[("a.py", CLEAN)])?;
    let config = fs::read_to_string(dir.path().join("ruff.toml"))?;
    assert!(config.contains("line-length = 100"), "{config}");
    write(dir.path(), &[("ruff.toml", "line-length = 200\n")])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert_eq!(out.matches("ruff.toml differs").count(), 1, "{out}");
    Ok(())
}

#[test]
fn ruff_format_reports_a_diff_and_fix_formats_the_file() -> TestResult {
    let dir = settled(&[("a.py", CLEAN)])?;
    write(
        dir.path(),
        &[("a.py", &CLEAN.replace("left + right", "left+right"))],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("== ruff-format (1 files)\n"), "{out}");
    assert!(out.contains("ruff-format: failed\n"), "{out}");
    fixed(dir.path())?;
    assert_eq!(fs::read_to_string(dir.path().join("a.py"))?, CLEAN);
    Ok(())
}

#[test]
fn a_python_file_that_ruff_rejects_fails_with_native_output() -> TestResult {
    let dir = settled(&[("a.py", CLEAN)])?;
    write(dir.path(), &[("b.py", "import os\n")])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("== ruff (2 files)\n"), "{out}");
    assert!(out.contains("D100"), "{out}");
    assert!(out.contains("ruff: failed\n"), "{out}");
    Ok(())
}

#[test]
fn a_nested_ruff_config_fails_and_does_not_change_the_settings() -> TestResult {
    let dir = settled(&[("a.py", CLEAN)])?;
    let long = format!("\"\"\"A module.\"\"\"\n\n# {}\n", "word ".repeat(30));
    write(
        dir.path(),
        &[
            ("sub/ruff.toml", "line-length = 300\n"),
            ("sub/long.py", &long),
        ],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    assert_eq!(
        out.matches("sub/ruff.toml is a config file of").count(),
        1,
        "{out}"
    );
    assert!(out.contains("E501"), "{out}");
    Ok(())
}

#[test]
fn fix_applies_the_fixes_of_ruff() -> TestResult {
    let dir = settled(&[("a.py", CLEAN)])?;
    write(
        dir.path(),
        &[("b.py", "\"\"\"A module.\"\"\"\n\nimport os\n")],
    )?;
    repoctl(dir.path(), &["fix"])?;
    assert!(!fs::read_to_string(dir.path().join("b.py"))?.contains("import"));
    Ok(())
}

#[test]
fn vulture_reports_dead_code_under_its_header() -> TestResult {
    let dir = settled(&[("a.py", CLEAN)])?;
    let source = format!("{CLEAN}\n\ndef unused() -> None:\n    \"\"\"Do nothing.\"\"\"\n");
    write(dir.path(), &[("a.py", &source)])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("== vulture (1 files)\n"), "{out}");
    assert!(out.contains("a.py:11: unused function 'unused'"), "{out}");
    assert!(out.contains("vulture: failed\n"), "{out}");
    Ok(())
}

#[test]
fn the_generated_vulture_file_is_the_one_that_vulture_reads() -> TestResult {
    let dir = settled(&[("a.py", CLEAN)])?;
    let source = format!("{CLEAN}\n\ndef unused() -> None:\n    \"\"\"Do nothing.\"\"\"\n");
    write(
        dir.path(),
        &[
            ("a.py", &source),
            ("vulture.toml", "[tool.vulture]\nmin_confidence = 100\n"),
        ],
    )?;
    let (code, out) = check(dir.path())?;
    // The file differs from the generated file, and vulture reads it: it hides the 60% finding.
    assert_eq!(code, Some(1), "{out}");
    assert!(
        out.contains("vulture.toml differs from the generated file"),
        "{out}"
    );
    assert!(out.contains("vulture: passed\n"), "{out}");
    Ok(())
}

#[test]
fn ty_without_a_venv_exits_two_with_the_hint() -> TestResult {
    let dir = repository(&[("pyproject.toml", PYPROJECT), ("a.py", CLEAN)])?;
    let error = check_cannot_run(dir.path())?;
    assert!(error.contains(".venv is missing in"), "{error}");
    assert!(error.contains("uv sync"), "{error}");
    Ok(())
}

#[test]
fn deptry_without_a_lock_file_exits_two_with_the_hint() -> TestResult {
    let dir = repository(&[
        ("mise.toml", MISE),
        ("pyproject.toml", PYPROJECT),
        ("a.py", CLEAN),
    ])?;
    fs::create_dir(dir.path().join(".venv"))?;
    let error = check_cannot_run(dir.path())?;
    assert!(error.contains("uv.lock is missing in"), "{error}");
    assert!(error.contains("uv lock"), "{error}");
    Ok(())
}

#[test]
fn ty_reports_a_type_error_and_ignores_a_nested_config() -> TestResult {
    // osv-scanner finds no package in a lock file without a dependency.
    let dir = project("dependencies = [\"idna>=3\"]", USES_IDNA)?;
    let bad = "\"\"\"A module.\"\"\"\n\n\ndef text(value: int) -> str:\n    \"\"\"Return the value.\"\"\"\n    return value\n";
    write(
        dir.path(),
        &[
            ("a.py", bad),
            ("sub/ty.toml", "[rules]\nall = \"ignore\"\n"),
        ],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("== ty (.)\n"), "{out}");
    assert!(out.contains("invalid-return-type"), "{out}");
    assert!(out.contains("sub/ty.toml is a config file of ty."), "{out}");
    Ok(())
}

#[test]
fn deptry_reports_an_unused_and_a_missing_dependency() -> TestResult {
    let dir = project("dependencies = [\"idna>=3\"]", CLEAN)?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("== deptry (.)\n"), "{out}");
    assert!(
        out.contains("DEP002 'idna' defined as a dependency but not used"),
        "{out}"
    );
    let source = format!("{CLEAN}\n\nimport requests\n");
    write(dir.path(), &[("a.py", &source)])?;
    let (_, out) = check(dir.path())?;
    assert!(
        out.contains("DEP001 'requests' imported but missing"),
        "{out}"
    );
    Ok(())
}

#[test]
fn deptry_passes_on_a_src_layout_and_leaves_no_tracked_change() -> TestResult {
    let pyproject = format!(
        "{PYPROJECT}\n[build-system]\nrequires = [\"uv_build>=0.9\"]\nbuild-backend = \"uv_build\"\n"
    );
    let dir = repository(&[
        (".gitignore", GITIGNORE),
        ("mise.toml", MISE),
        ("pyproject.toml", &pyproject),
        ("src/demo/__init__.py", CLEAN),
        (
            "src/demo/other.py",
            "\"\"\"Other.\"\"\"\n\nfrom demo import add\n\n__all__ = [\"add\"]\n",
        ),
    ])?;
    uv(dir.path(), &["sync"])?;
    fixed(dir.path())?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("deptry: passed\n"), "{out}");
    let status = Command::new("git")
        .args(["status", "--short"])
        .current_dir(dir.path())
        .output()?;
    assert!(
        !text(&status.stdout).contains(" M "),
        "{}",
        text(&status.stdout)
    );
    Ok(())
}
