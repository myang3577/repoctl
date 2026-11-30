//! actionlint, `ShellCheck`, and zizmor on GitHub Actions workflows.

use crate::common::{TestResult, check, repoctl, settled, text, write};

const PATH: &str = ".github/workflows/ci.yml";

/// A workflow that passes the pedantic persona of zizmor.
const CLEAN: &str = "---
name: CI
on:
  push:
    branches: [main]
permissions: {}
concurrency:
  group: ${{ github.workflow }}-${{ github.ref }}
  cancel-in-progress: true
jobs:
  test:
    name: Test
    runs-on: ubuntu-latest
    steps:
      - name: Greet
        run: echo \"hello\"
";

#[test]
fn a_clean_workflow_passes_all_tools() -> TestResult {
    let dir = settled(&[(PATH, CLEAN)])?;
    let selected = text(&repoctl(dir.path(), &["tools"])?.stdout);
    for tool in ["oxfmt", "yamllint", "actionlint", "zizmor"] {
        assert!(
            selected.contains(&format!("{tool}: ")),
            "{tool}: {selected}"
        );
    }
    assert!(
        selected.contains("GitHub Actions: type check: actionlint\n"),
        "{selected}"
    );
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(0), "{out}");
    assert!(!out.contains("== zizmor"), "{out}");
    Ok(())
}

#[test]
fn actionlint_reports_an_unknown_property_and_shellcheck_runs() -> TestResult {
    let dir = settled(&[(PATH, CLEAN)])?;
    let workflow = CLEAN
        .replace("${{ github.ref }}", "${{ github.nothing }}")
        .replace("echo \"hello\"", "echo $HOME");
    write(dir.path(), &[(PATH, &workflow)])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("== actionlint (1 files)\n"), "{out}");
    assert!(out.contains("[expression]"), "{out}");
    assert!(out.contains("SC2086"), "{out}");
    Ok(())
}

#[test]
fn zizmor_reports_an_unpinned_action_and_ignores_an_ignore_comment() -> TestResult {
    let dir = settled(&[(PATH, CLEAN)])?;
    let workflow = format!(
        "{CLEAN}      - name: Check out\n        uses: actions/checkout@v4 # zizmor: ignore[unpinned-uses]\n        with:\n          persist-credentials: false\n"
    );
    write(dir.path(), &[(PATH, &workflow)])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("== zizmor (1 files)\n"), "{out}");
    assert!(out.contains("unpinned-uses"), "{out}");
    Ok(())
}

#[test]
fn an_actionlint_config_of_the_project_fails_the_check() -> TestResult {
    let dir = settled(&[(PATH, CLEAN)])?;
    write(
        dir.path(),
        &[(
            ".github/actionlint.yaml",
            "---\nself-hosted-runner:\n  labels: []\n",
        )],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(
        out.contains(".github/actionlint.yaml is a config file of actionlint."),
        "{out}"
    );
    Ok(())
}
