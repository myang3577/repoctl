//! ruff, ruff-format, ty, vulture, and deptry on Python, each through the real tool. The
//! tests with a project need uv and the network for the environment.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::common::{
    TestResult, check, check_cannot_run, fix_output, fixed, repoctl, repository, settled, text,
    write,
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
fn uv_project(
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
    Ok(dir)
}

/// A uv project with generated files written by `repoctl fix`.
fn project(
    dependencies: &str,
    source: &str,
) -> Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    let dir = uv_project(dependencies, source)?;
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
    assert!(out.contains("invalid-explicit-return"), "{out}");
    assert!(out.contains("sub/ty.toml is a config file of ty."), "{out}");
    Ok(())
}

#[test]
fn an_ignored_vulns_rule_lets_osv_scanner_accept_one_named_advisory() -> TestResult {
    let advisory = "GHSA-jjg7-2v4v-x38h";
    let dir = uv_project("dependencies = [\"idna==3.6\"]", USES_IDNA)?;
    let (code, out) = fix_output(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    let row = format!("osv.dev/{advisory}");
    assert!(out.contains(&row), "{out}");
    let other = "osv.dev/GHSA-65pc-fj4g-8rjx";
    assert!(out.contains(other), "{out}");
    let rules = format!(
        "[[rules]]\ntool = \"osv-scanner\"\nkey = \"IgnoredVulns\"\nvalue = [{{ id = \"{advisory}\", effectiveUntil = 2100-01-01, reason = \"The test accepts this advisory.\" }}]\nreason = \"The test needs one named advisory exception.\"\n"
    );
    write(dir.path(), &[("repoctl.toml", &rules)])?;
    let (_, out) = fix_output(dir.path())?;
    assert!(!out.contains(&row), "{out}");
    assert!(out.contains(other), "{out}");
    assert!(!out.contains("deprecated"), "{out}");
    Ok(())
}

#[test]
fn deptry_reports_an_unused_and_a_missing_dependency() -> TestResult {
    let dir = uv_project("dependencies = [\"idna>=3\"]", CLEAN)?;
    let (code, out) = fix_output(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("== deptry (.)\n"), "{out}");
    assert!(
        out.contains("DEP002 'idna' defined as a dependency but not used"),
        "{out}"
    );
    missing_import_report(dir.path())?;
    Ok(())
}

/// The report after `a.py` imports a package that the project does not declare.
fn missing_import_report(root: &Path) -> Result<String, Box<dyn std::error::Error>> {
    let source = format!("{CLEAN}\n\nimport requests\n");
    write(root, &[("a.py", &source)])?;
    let (_, out) = check(root)?;
    assert!(
        out.contains("DEP001 'requests' imported but missing"),
        "{out}"
    );
    Ok(out)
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
    let (code, out) = fix_output(dir.path())?;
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

const ALLOW_IDNA: &str = "[[allow]]\ntool = \"deptry\"\nrule = \"DEP002\"\npath = \
                          \"pyproject.toml\"\npackage = \"idna\"\nreason = \"A plugin loads it\"\n";

#[test]
fn an_allow_turns_one_deptry_rule_off_for_one_package() -> TestResult {
    let dir = uv_project("dependencies = [\"idna>=3\"]", CLEAN)?;
    write(dir.path(), &[("repoctl.toml", ALLOW_IDNA)])?;
    let (code, out) = fix_output(dir.path())?;
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("deptry: passed\n"), "{out}");
    let out = missing_import_report(dir.path())?;
    assert!(!out.contains("DEP002"), "{out}");
    Ok(())
}

/// The annotation needs no import at run time from Python 3.14. For a lower version, ruff
/// reports TC004.
const TYPE_ONLY_IMPORT: &str = "\"\"\"A module.\"\"\"\n\nfrom typing import TYPE_CHECKING\n\nimport \
                                idna\n\nif TYPE_CHECKING:\n    from pathlib import Path\n\n__all__ \
                                = [\"name\"]\n\n\ndef name(path: Path) -> str:\n    \
                                \"\"\"Return the name.\"\"\"\n    return \
                                idna.decode(path.name)\n";
/// `demo` is the package of the project, so its import is in a block after `idna`. With no
/// `src` setting, ruff sorts the two imports into one block.
const FIRST_PARTY_IMPORT: &str = "\"\"\"Tests of demo.\"\"\"\n\nimport idna\n\nfrom demo import \
                                  name\n\n__all__ = [\"idna\", \"name\"]\n";

#[test]
fn ruff_gets_the_version_and_the_paths_of_a_project_in_a_directory() -> TestResult {
    let pyproject = format!(
        "{}\n[build-system]\nrequires = [\"uv_build>=0.9\"]\nbuild-backend = \"uv_build\"\n",
        PYPROJECT
            .replace(">=3.12", ">=3.14")
            .replace("dependencies = []", "dependencies = [\"idna>=3\"]")
    );
    let dir = repository(&[
        (".gitignore", GITIGNORE),
        ("mise.toml", MISE),
        ("python/pyproject.toml", &pyproject),
        ("python/src/demo/__init__.py", TYPE_ONLY_IMPORT),
        ("python/tests/test_demo.py", FIRST_PARTY_IMPORT),
    ])?;
    uv(&dir.path().join("python"), &["sync"])?;
    fixed(dir.path())?;
    let config = fs::read_to_string(dir.path().join("ruff.toml"))?;
    assert!(
        config.contains("src = [\"python\", \"python/src\"]\ntarget-version = \"py314\"\n"),
        "{config}"
    );
    let tests = fs::read_to_string(dir.path().join("python/tests/test_demo.py"))?;
    assert_eq!(tests, FIRST_PARTY_IMPORT);
    Ok(())
}
