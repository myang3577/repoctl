use std::path::{Path, PathBuf};

use crate::run::mise::{ensure_available, install, prepare};
use crate::select::Selection;
use crate::tools::{BuiltIn, Scope, Source, Tool};

const BUILT_IN: Tool = Tool {
    name: "inside",
    source: Source::BuiltIn(BuiltIn::Structlint),
    globs: &[],
    scope: Scope::Files,
    prefix: "",
    check: &[],
    fix: None,
    config: None,
    others: &[],
    rule_keys: &[],
    extension: None,
    project_check: None,
};

const MISSING: Tool = Tool {
    name: "missing",
    source: Source::Managed {
        package: "repoctl-no-such-package",
        version: "1.0.0",
        runtime: &[],
    },
    globs: &[],
    scope: Scope::Files,
    prefix: "",
    check: &[],
    fix: None,
    config: None,
    others: &[],
    rule_keys: &[],
    extension: None,
    project_check: None,
};

fn selection(tool: &Tool) -> Selection<'_> {
    Selection {
        tool,
        files: vec![PathBuf::from("a.py")],
        matched: Vec::new(),
        directories: Vec::new(),
    }
}

#[test]
fn built_in_tools_need_no_mise() {
    assert!(prepare(&[selection(&BUILT_IN)], Path::new(".")).is_ok());
}

#[test]
fn a_missing_program_gives_the_install_help() {
    let error = ensure_available("repoctl-no-such-program")
        .err()
        .map(|e| e.to_string());
    let text = error.unwrap_or_default();
    assert!(text.contains("cannot run repoctl-no-such-program"));
    assert!(text.contains("curl https://mise.run | sh"));
    assert!(text.contains("https://mise.jdx.dev/getting-started.html"));
}

#[test]
fn a_program_that_starts_is_available() {
    assert!(ensure_available("git").is_ok());
}

#[test]
fn an_install_with_a_missing_program_is_a_problem() {
    let problem = install("repoctl-no-such-program", &std::env::temp_dir(), "a", "1");
    assert!(problem.is_some_and(|text| text.starts_with("cannot run repoctl-no-such-program")));
}

#[test]
fn a_package_that_does_not_exist_stops_the_run() {
    let error = prepare(&[selection(&BUILT_IN), selection(&MISSING)], Path::new(".")).err();
    let text = error.map(|fatal| fatal.to_string()).unwrap_or_default();
    assert!(
        text.contains("cannot install repoctl-no-such-package@1.0.0"),
        "{text}"
    );
}
