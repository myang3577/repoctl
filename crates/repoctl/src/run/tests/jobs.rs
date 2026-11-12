use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::run::{Job, Mode, Work, jobs as try_jobs};
use crate::select::Selection;
use crate::tools::{BuiltIn, CONFIG, Config, ConfigPass, Scope, Source, Tool};

const MANAGED: Tool = Tool {
    name: "demo",
    source: Source::Managed {
        package: "demo-package",
        version: "1.2.3",
        runtime: &[],
    },
    globs: &[],
    scope: Scope::Files,
    prefix: "",
    check: &["demo", "check", CONFIG, "--quiet"],
    fix: Some(&["demo", "fix", CONFIG]),
    config: Some(Config {
        content: "",
        path: "demo.toml",
        pass: ConfigPass::Flag("--config"),
    }),
    others: &[],
    rule_keys: &[],
    extension: None,
    project_check: None,
};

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

/// The jobs, or none when the list is not valid.
fn jobs<'a>(
    selections: &'a [Selection<'a>],
    mode: Mode,
    root: &'a Path,
    all_files: &'a [PathBuf],
    limit: usize,
) -> Vec<Job<'a>> {
    try_jobs(selections, mode, root, all_files, limit).unwrap_or_default()
}

fn selection<'a>(tool: &'a Tool, names: &[&str]) -> Selection<'a> {
    Selection {
        tool,
        files: names.iter().map(PathBuf::from).collect(),
        matched: Vec::new(),
        directories: Vec::new(),
    }
}

fn argv(work: &Work<'_>) -> Vec<String> {
    match work {
        Work::Process { argv, .. } => argv
            .iter()
            .map(|a: &OsString| a.to_string_lossy().into_owned())
            .collect(),
        Work::BuiltIn { .. } => Vec::new(),
    }
}

#[test]
fn a_managed_tool_runs_through_mise_with_the_config_and_the_files() {
    let selections = [selection(&MANAGED, &["a.py", "b.py"])];
    let jobs = jobs(&selections, Mode::Check, Path::new("/root"), &[], 100_000);
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].detail, "2 files");
    assert_eq!(
        argv(&jobs[0].work),
        [
            "mise",
            "x",
            "demo-package@1.2.3",
            "--",
            "demo",
            "check",
            "--config",
            "demo.toml",
            "--quiet",
            "a.py",
            "b.py"
        ]
    );
    assert!(
        matches!(&jobs[0].work, Work::Process { directory, .. } if directory == Path::new("/root"))
    );
}

#[test]
fn fix_uses_the_fix_command() {
    let selections = [selection(&MANAGED, &["a.py"])];
    let jobs = jobs(&selections, Mode::Fix, Path::new("."), &[], 100_000);
    assert_eq!(
        &argv(&jobs[0].work)[3..],
        ["--", "demo", "fix", "--config", "demo.toml", "a.py"]
    );
}

#[test]
fn a_tool_without_a_fix_command_has_no_fix_job() {
    let tool = Tool {
        fix: None,
        ..MANAGED
    };
    let selections = [selection(&tool, &["a.py"]), selection(&BUILT_IN, &["a.py"])];
    assert!(jobs(&selections, Mode::Fix, Path::new("."), &[], 100_000).is_empty());
}

#[test]
fn a_long_file_list_makes_batches_with_the_fixed_part_counted() {
    let selections = [selection(&MANAGED, &["a1.py", "a2.py", "a3.py"])];
    // The fixed part is mise, x, demo-package@1.2.3, --, demo, check, --config,
    // demo.toml, and --quiet: 85. Each file costs 8.
    let fits_two = 85 + 16;
    let jobs = jobs(&selections, Mode::Check, Path::new("."), &[], fits_two);
    let details: Vec<&str> = jobs.iter().map(|job| job.detail.as_str()).collect();
    assert_eq!(details, ["2 files", "1 files"]);
    assert_eq!(&argv(&jobs[1].work)[9..], ["a3.py"]);
}

#[test]
fn a_built_in_tool_has_one_job_with_all_files() {
    let selections = [selection(&BUILT_IN, &["a.py", "b.py"])];
    let all = [
        PathBuf::from("a.py"),
        PathBuf::from("b.py"),
        PathBuf::from("c.py"),
    ];
    let jobs = jobs(&selections, Mode::Check, Path::new("."), &all, 10);
    assert_eq!(jobs.len(), 1);
    assert!(
        matches!(&jobs[0].work, Work::BuiltIn { files, all_files, .. } if files.len() == 2 && all_files.len() == 3)
    );
}

#[test]
fn jobs_are_in_the_order_of_the_selections() {
    let selections = [
        selection(&BUILT_IN, &["a.py"]),
        selection(&MANAGED, &["a.py"]),
    ];
    let order: Vec<usize> = jobs(&selections, Mode::Check, Path::new("."), &[], 100_000)
        .iter()
        .map(|job| job.selection)
        .collect();
    assert_eq!(order, [0, 1]);
}
