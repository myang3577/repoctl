use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::TestResult;
use crate::files::Commits;
use crate::run::{Environment, Job, Mode, Scan, Work, jobs as try_jobs};
use crate::select::Selection;
use crate::tools::fixtures::{BASE, MANAGED_SOURCE, config};
use crate::tools::{CONFIG, Config, ConfigPass, Markers, Package, Scope, Source, Tool};

const MANAGED: Tool = Tool {
    source: MANAGED_SOURCE,
    check: &["demo", "check", CONFIG, "--quiet"],
    fix: Some(&["demo", "fix", CONFIG]),
    config: Some(config("")),
    ..BASE
};

const BUILT_IN: Tool = Tool {
    name: "inside",
    ..BASE
};

/// The jobs, or none when the list is not valid.
fn jobs<'a>(
    selections: &'a [Selection<'a>],
    mode: Mode,
    root: &'a Path,
    all_files: &'a [PathBuf],
    limit: usize,
) -> Vec<Job<'a>> {
    try_jobs(
        selections,
        mode,
        root,
        all_files,
        limit,
        &Scan::Staged,
        &Environment::default(),
    )
    .unwrap_or_default()
}

fn selection<'a>(tool: &'a Tool, names: &[&str]) -> Selection<'a> {
    Selection {
        tool,
        files: names.iter().map(PathBuf::from).collect(),
        matched: Vec::new(),
        directories: Vec::new(),
        arguments: Vec::new(),
    }
}

/// The command line of the first job of `tool` for the files `names`.
fn first_argv(tool: &Tool, names: &[&str]) -> Vec<String> {
    let selections = [selection(tool, names)];
    argv(&jobs(&selections, Mode::Check, Path::new("."), &[], 100_000)[0].work)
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
    // demo.toml, and --quiet: 139. Each file costs 14.
    let fits_two = 139 + 28;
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

const NODE: Package = Package {
    name: "node",
    version: "9.9.9",
};

const NPM: Tool = Tool {
    name: "npm-tool",
    source: Source::Managed {
        package: "npm:demo",
        version: "2.0.0",
        runtime: &[NODE],
    },
    prefix: ":",
    config: None,
    check: &["demo"],
    ..MANAGED
};

const PROJECT: Tool = Tool {
    name: "project-tool",
    source: Source::Project {
        toolchain: "rust",
        install_hint: "pin it",
        version: &["demo", "--version"],
        pinned: &[],
    },
    config: None,
    check: &["demo", "run"],
    ..MANAGED
};

const IN_DIRECTORY: Tool = Tool {
    name: "directory-tool",
    scope: Scope::Directory {
        markers: Markers::CargoRoot,
    },
    config: Some(Config {
        content: "",
        path: "dir.toml",
        pass: ConfigPass::Env("DEMO_CONF_DIR"),
    }),
    check: &["demo", "run"],
    ..MANAGED
};

fn directories<'a>(tool: &'a Tool, directories: &[&str]) -> Selection<'a> {
    Selection {
        files: vec![PathBuf::from("a.rs")],
        ..Selection::in_directories(tool, directories)
    }
}

#[test]
fn a_runtime_package_comes_before_the_tool_and_the_prefix_is_in_each_file() {
    assert_eq!(
        first_argv(&NPM, &["a.md", "b.md"]),
        [
            "mise",
            "x",
            "node@9.9.9",
            "npm:demo@2.0.0",
            "--",
            "demo",
            ":a.md",
            ":b.md"
        ]
    );
}

#[test]
fn the_prefix_counts_in_the_size_of_a_batch() {
    let selections = [selection(&NPM, &["a1.md", "a2.md"])];
    // The fixed part is mise, x, node@9.9.9, npm:demo@2.0.0, --, and demo: 89. Each file
    // costs 14 and its prefix 1.
    let almost_fits_two = 89 + 29;
    let jobs = jobs(
        &selections,
        Mode::Check,
        Path::new("."),
        &[],
        almost_fits_two,
    );
    assert_eq!(jobs.len(), 2);
}

#[test]
fn a_project_tool_runs_through_mise_without_a_package() {
    assert_eq!(
        first_argv(&PROJECT, &["a.rs"]),
        ["mise", "x", "--", "demo", "run", "a.rs"]
    );
}

const REPOSITORY: Tool = Tool {
    scope: Scope::Repository,
    check: &["demo", "git", CONFIG],
    ..MANAGED
};

/// The detail and the arguments after the check command, for each job of a `Repository`
/// tool.
fn repository_runs(scan: &Scan) -> Vec<(String, Vec<String>)> {
    let selections = [selection(&REPOSITORY, &["a.py", "b.py"])];
    let jobs = try_jobs(
        &selections,
        Mode::Check,
        Path::new("."),
        &[],
        100_000,
        scan,
        &Environment::default(),
    );
    jobs.unwrap_or_default()
        .iter()
        .map(|job| (job.detail.clone(), argv(&job.work)[8..].to_vec()))
        .collect()
}

fn run(detail: &str, arguments: &[&str]) -> (String, Vec<String>) {
    (
        detail.to_owned(),
        arguments.iter().map(|&a| a.to_owned()).collect(),
    )
}

#[test]
fn a_repository_tool_with_staged_changes_has_one_run_without_files() {
    assert_eq!(
        repository_runs(&Scan::Staged),
        [run("staged", &["--pre-commit", "--staged"])]
    );
}

#[test]
fn a_full_scan_has_a_run_for_each_of_staged_unstaged_and_branch_commits() {
    let scan = Scan::Full(Commits::Since("abc123".to_owned()));
    assert_eq!(
        repository_runs(&scan),
        [
            run("staged", &["--pre-commit", "--staged"]),
            run("unstaged", &["--pre-commit"]),
            run("commits", &["--log-opts=abc123..HEAD"]),
        ]
    );
}

#[test]
fn a_full_scan_without_a_default_branch_scans_all_commits() {
    let runs = repository_runs(&Scan::Full(Commits::All));
    assert_eq!(runs.len(), 3);
    assert_eq!(runs[2], run("commits", &[]));
}

#[test]
fn a_full_scan_skips_the_commits_when_head_is_the_base() {
    let runs = repository_runs(&Scan::Full(Commits::Empty));
    let details: Vec<&str> = runs.iter().map(|(detail, _)| detail.as_str()).collect();
    assert_eq!(details, ["staged", "unstaged"]);
}

#[test]
fn a_whole_tool_has_one_job_with_all_files() {
    let tool = Tool {
        scope: Scope::Whole,
        ..MANAGED
    };
    let selections = [selection(&tool, &["a.py", "b.py", "c.py"])];
    let jobs = jobs(&selections, Mode::Check, Path::new("."), &[], 100_000);
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].detail, "3 files");
}

#[test]
fn a_whole_tool_that_does_not_fit_in_one_command_line_is_an_error() {
    let tool = Tool {
        scope: Scope::Whole,
        ..MANAGED
    };
    let selections = [selection(&tool, &["a.py", "b.py", "c.py"])];
    let error = try_jobs(
        &selections,
        Mode::Check,
        Path::new("."),
        &[],
        100,
        &Scan::Staged,
        &Environment::default(),
    )
    .err();
    let text = error.map(|fatal| fatal.to_string()).unwrap_or_default();
    assert!(
        text.contains("demo needs all its 3 files in one run"),
        "{text}"
    );
}

#[test]
fn a_directory_tool_runs_in_each_directory_with_the_config_directory_in_the_environment() {
    let selections = [directories(&IN_DIRECTORY, &["", "sub"])];
    let jobs = jobs(&selections, Mode::Check, Path::new("/root"), &[], 100_000);
    let details: Vec<&str> = jobs.iter().map(|job| job.detail.as_str()).collect();
    assert_eq!(details, [".", "sub"]);
    assert_eq!(&argv(&jobs[1].work)[3..], ["--", "demo", "run"]);
    let Work::Process { directory, env, .. } = &jobs[1].work else {
        return;
    };
    assert_eq!(directory, &Path::new("/root").join("sub"));
    assert_eq!(
        env,
        &[("DEMO_CONF_DIR".to_owned(), directory.clone().into())]
    );
}

const WITH_SRC: Tool = Tool {
    check: &["demo", "."],
    optional_paths: &["src"],
    ..IN_DIRECTORY
};

#[test]
fn an_optional_path_is_an_argument_only_when_the_directory_exists() -> TestResult {
    let flat = tempfile::tempdir()?;
    let layout = tempfile::tempdir()?;
    std::fs::create_dir_all(layout.path().join("sub/src"))?;
    std::fs::create_dir_all(flat.path().join("sub"))?;
    let selections = [directories(&WITH_SRC, &["sub"])];
    let flat_jobs = jobs(&selections, Mode::Check, flat.path(), &[], 100_000);
    assert_eq!(&argv(&flat_jobs[0].work)[3..], ["--", "demo", "."]);
    let layout_jobs = jobs(&selections, Mode::Check, layout.path(), &[], 100_000);
    assert_eq!(&argv(&layout_jobs[0].work)[3..], ["--", "demo", ".", "src"]);
    Ok(())
}

#[test]
fn layout_arguments_follow_the_command_and_come_before_the_optional_paths() -> TestResult {
    let dir = tempfile::tempdir()?;
    std::fs::create_dir_all(dir.path().join("src"))?;
    let selection = Selection {
        arguments: vec![vec!["-test".to_owned(), "./...".to_owned()]],
        ..directories(&WITH_SRC, &[""])
    };
    let selections = [selection];
    let jobs = jobs(&selections, Mode::Check, dir.path(), &[], 100_000);
    assert_eq!(
        &argv(&jobs[0].work)[3..],
        ["--", "demo", ".", "-test", "./...", "src"]
    );
    Ok(())
}
