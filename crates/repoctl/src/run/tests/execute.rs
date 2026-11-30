use std::ffi::OsString;
use std::path::PathBuf;

use super::execute;
use crate::run::{Event, Job, Work};

fn git(index: usize, arguments: &[&str]) -> Job<'static> {
    let mut argv = vec![OsString::from("git")];
    argv.extend(arguments.iter().map(OsString::from));
    Job {
        selection: index,
        priority: 0,
        detail: format!("job {index}"),
        work: Work::Process {
            argv,
            directory: PathBuf::from("."),
            env: Vec::new(),
            fails_on_output: false,
        },
    }
}

#[test]
fn exit_zero_passes_and_stdout_is_captured() {
    let results = execute(vec![git(0, &["--version"])], 1).map_err(|e| e.to_string());
    let results = results.unwrap_or_default();
    assert!(results[0].outcome.passed);
    assert!(String::from_utf8_lossy(&results[0].outcome.stdout).starts_with("git version"));
    assert_eq!(results[0].outcome.stderr.len(), 0);
}

#[test]
fn another_exit_status_fails_and_stderr_is_captured() {
    let results = execute(vec![git(0, &["no-such-subcommand-of-repoctl"])], 1).unwrap_or_default();
    assert!(!results[0].outcome.passed);
    assert_eq!(results[0].outcome.stdout.len(), 0);
    assert_ne!(results[0].outcome.stderr.len(), 0);
}

#[test]
fn stdout_and_stderr_are_not_mixed() {
    let results = execute(
        vec![git(0, &["--version"]), git(1, &["--bad-option-of-repoctl"])],
        2,
    )
    .unwrap_or_default();
    assert_ne!(results[0].outcome.stdout.len(), 0);
    assert_eq!(results[0].outcome.stderr.len(), 0);
    assert_eq!(results[1].outcome.stdout.len(), 0);
    assert_ne!(results[1].outcome.stderr.len(), 0);
}

#[test]
fn results_keep_the_order_of_the_jobs() {
    let jobs: Vec<Job<'_>> = (0..6).map(|index| git(index, &["--version"])).collect();
    let results = execute(jobs, 3).unwrap_or_default();
    let selections: Vec<usize> = results.iter().map(|result| result.selection).collect();
    assert_eq!(selections, [0, 1, 2, 3, 4, 5]);
}

#[test]
fn a_program_that_does_not_start_is_an_error_of_repoctl() {
    let job = Job {
        selection: 0,
        priority: 0,
        detail: String::new(),
        work: Work::Process {
            argv: vec![OsString::from("repoctl-no-such-program")],
            directory: PathBuf::from("."),
            env: Vec::new(),
            fails_on_output: false,
        },
    };
    let error = execute(vec![job], 1).err().map(|fatal| fatal.to_string());
    assert!(error.is_some_and(|text| text.contains("cannot run repoctl-no-such-program")));
}

#[test]
fn an_empty_command_is_an_error() {
    let job = Job {
        selection: 0,
        priority: 0,
        detail: String::new(),
        work: Work::Process {
            argv: Vec::new(),
            directory: PathBuf::from("."),
            env: Vec::new(),
            fails_on_output: false,
        },
    };
    assert!(execute(vec![job], 1).is_err());
}

#[cfg(unix)]
#[test]
fn a_signal_is_a_failure() {
    let results = execute(vec![git(0, &[])], 1).unwrap_or_default();
    drop(results);
    let job = Job {
        selection: 0,
        priority: 0,
        detail: String::new(),
        work: Work::Process {
            argv: ["sh", "-c", "kill -9 $$"].map(OsString::from).to_vec(),
            directory: PathBuf::from("."),
            env: Vec::new(),
            fails_on_output: false,
        },
    };
    let results = execute(vec![job], 1).unwrap_or_default();
    assert!(!results[0].outcome.passed);
}

fn with_output_rule(arguments: &[&str], fails_on_output: bool) -> Job<'static> {
    let mut job = git(0, arguments);
    if let Work::Process {
        fails_on_output: flag,
        ..
    } = &mut job.work
    {
        *flag = fails_on_output;
    }
    job
}

#[test]
fn output_on_stdout_is_a_failure_only_when_the_tool_says_so() {
    let run = |arguments: &[&str], rule: bool| {
        let results = execute(vec![with_output_rule(arguments, rule)], 1).unwrap_or_default();
        results[0].outcome.passed
    };
    assert!(run(&["--version"], false));
    assert!(!run(&["--version"], true));
    assert!(run(&["check-ref-format", "refs/heads/a"], true));
}

#[test]
fn each_job_reports_a_start_and_a_finish() {
    let jobs = vec![
        git(0, &["--version"]),
        git(1, &["no-such-subcommand-of-repoctl"]),
        git(1, &["--version"]),
    ];
    let mut events = Vec::new();
    let results = crate::run::execute(jobs, 2, |event| match event {
        Event::Started { selection } => events.push(format!("start {selection}")),
        Event::Finished {
            selection,
            detail,
            outcome,
        } => events.push(format!("finish {selection} {detail} {}", outcome.passed)),
        Event::Tick => {}
    });
    assert_eq!(results.map_or(0, |results| results.len()), 3);
    events.sort();
    assert_eq!(
        events,
        [
            "finish 0 job 0 true",
            "finish 1 job 1 false",
            "finish 1 job 1 true",
            "start 0",
            "start 1",
            "start 1",
        ]
    );
}
