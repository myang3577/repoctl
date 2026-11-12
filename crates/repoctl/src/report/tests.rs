use crate::run::{Outcome, RunResult};
use crate::select::Selection;
use crate::tools::{BuiltIn, Scope, Source, Tool};

use super::print;

const fn tool(name: &'static str) -> Tool {
    Tool {
        name,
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
    }
}

const FIRST: Tool = tool("first");
const SECOND: Tool = tool("second");

fn selections() -> Vec<Selection<'static>> {
    [&FIRST, &SECOND]
        .into_iter()
        .map(|tool| Selection {
            tool,
            files: Vec::new(),
            matched: Vec::new(),
            directories: Vec::new(),
        })
        .collect()
}

fn result(selection: usize, passed: bool, stdout: &str, stderr: &str) -> RunResult {
    RunResult {
        selection,
        detail: "2 files".to_owned(),
        outcome: Outcome {
            passed,
            stdout: stdout.as_bytes().to_vec(),
            stderr: stderr.as_bytes().to_vec(),
        },
    }
}

fn printed(problems: &[&str], results: &[RunResult]) -> (bool, String) {
    let problems: Vec<String> = problems.iter().map(|p| (*p).to_owned()).collect();
    let mut out = Vec::new();
    let failed = print(&mut out, &problems, &selections(), results).unwrap_or(false);
    (failed, String::from_utf8_lossy(&out).into_owned())
}

#[test]
fn passing_tools_without_output_have_no_header() {
    let (failed, text) = printed(&[], &[result(0, true, "", ""), result(1, true, "", "")]);
    assert!(!failed);
    assert_eq!(text, "first: passed\nsecond: passed\n");
}

#[test]
fn a_failed_tool_prints_its_output_under_a_header() {
    let (failed, text) = printed(
        &[],
        &[result(0, true, "", ""), result(1, false, "out\n", "err\n")],
    );
    assert!(failed);
    assert_eq!(
        text,
        "== second (2 files)\nout\nerr\nfirst: passed\nsecond: failed\n"
    );
}

#[test]
fn a_failed_tool_without_output_has_a_header() {
    let (failed, text) = printed(&[], &[result(0, false, "", ""), result(1, true, "", "")]);
    assert!(failed);
    assert_eq!(text, "== first (2 files)\nfirst: failed\nsecond: passed\n");
}

#[test]
fn a_passed_tool_with_output_has_a_header() {
    let (failed, text) = printed(&[], &[result(0, true, "note", ""), result(1, true, "", "")]);
    assert!(!failed);
    assert_eq!(
        text,
        "== first (2 files)\nnote\nfirst: passed\nsecond: passed\n"
    );
}

#[test]
fn a_tool_fails_when_one_of_its_runs_fails() {
    let (failed, text) = printed(
        &[],
        &[
            result(0, true, "", ""),
            result(0, false, "", ""),
            result(1, true, "", ""),
        ],
    );
    assert!(failed);
    assert!(text.contains("first: failed\nsecond: passed\n"));
}

#[test]
fn problems_of_repoctl_come_first_and_fail_the_run() {
    let (failed, text) = printed(
        &["ruff.toml is missing"],
        &[result(0, true, "", ""), result(1, true, "", "")],
    );
    assert!(failed);
    assert_eq!(
        text,
        "== repoctl\nruff.toml is missing\nfirst: passed\nsecond: passed\nrepoctl: failed\n"
    );
}
