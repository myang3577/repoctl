//! Running: builds the commands, runs them in parallel, and captures their output.

mod batch;
mod builtin;
mod jobs;
mod mise;
mod pin;
mod pool;
mod setup;

#[cfg(test)]
mod tests;

use std::ffi::{OsStr, OsString};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::{Fatal, Result};
use crate::files::Commits;
use crate::tools::BuiltIn;

pub(crate) use batch::limit;
pub(crate) use jobs::jobs;
pub(crate) use mise::{Environment, prepare};
use pool::Message;
pub(crate) use pool::{map, threads};

/// The command of a tool to run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// The `check` command. It changes no file.
    Check,
    /// The `fix` command.
    Fix,
}

/// What a `Repository` tool scans.
#[derive(Debug)]
pub(crate) enum Scan {
    /// The staged changes: `check --staged`.
    Staged,
    /// The uncommitted changes, and these commits.
    Full(Commits),
}

/// One run of a tool: one batch of files, or one in-process check.
pub(crate) struct Job<'a> {
    /// The index of the tool in the selections.
    pub(crate) selection: usize,
    /// Scheduling priority (higher starts earlier when running in parallel).
    pub(crate) priority: u8,
    /// What the run covers, such as `12 files`.
    pub(crate) detail: String,
    pub(crate) work: Work<'a>,
}

pub(crate) enum Work<'a> {
    /// An external program.
    Process {
        argv: Vec<OsString>,
        directory: PathBuf,
        /// Environment variables to set, in addition to the environment of repoctl.
        env: Vec<(String, OsString)>,
        /// An exit status 0 with output on stdout is a failure.
        fails_on_output: bool,
    },
    /// A tool inside repoctl. `files` are the files to check, and `all_files` are all
    /// files of the repository.
    BuiltIn {
        tool: BuiltIn,
        root: &'a Path,
        files: &'a [PathBuf],
        all_files: &'a [PathBuf],
    },
}

/// The captured result of one run. A pass is exit status 0.
pub(crate) struct Outcome {
    pub(crate) passed: bool,
    pub(crate) stdout: Vec<u8>,
    pub(crate) stderr: Vec<u8>,
}

/// An outcome with the selection of the job that made it.
pub(crate) struct RunResult {
    pub(crate) selection: usize,
    pub(crate) outcome: Outcome,
}

/// What happens while `execute` runs.
#[derive(Clone, Copy)]
pub(crate) enum Event<'a> {
    /// A job starts.
    Started { selection: usize },
    /// A job ends. A program that cannot start gives no event: `execute` returns it as an
    /// error.
    Finished {
        selection: usize,
        detail: &'a str,
        outcome: &'a Outcome,
    },
    /// No event came for a while. The display can redraw.
    Tick,
}

/// Runs the jobs on at most `threads` threads. The calling thread reports each event to
/// `observe` while the jobs run. The results are in the order of `jobs`.
/// A program that cannot start is an error of repoctl, not a failure of the tool.
pub(crate) fn execute(
    jobs: Vec<Job<'_>>,
    threads: usize,
    mut observe: impl FnMut(Event<'_>),
) -> Result<Vec<RunResult>> {
    let mut order: Vec<usize> = (0..jobs.len()).collect();
    if threads > 1 {
        // Start heavy jobs (Directory, Whole, Repository) before fast file-batch tools to
        // reduce tail latency while keeping results in selection order.
        order.sort_by(|&a, &b| jobs[b].priority.cmp(&jobs[a].priority));
    }
    let outcomes = pool::map_scheduled(
        &jobs,
        &order,
        threads,
        |job| run_one(&job.work),
        |message| match message {
            Message::Started(index) => observe(Event::Started {
                selection: jobs[index].selection,
            }),
            Message::Finished(index, Ok(outcome)) => observe(Event::Finished {
                selection: jobs[index].selection,
                detail: &jobs[index].detail,
                outcome,
            }),
            Message::Finished(_, Err(_)) => {}
            Message::Tick => observe(Event::Tick),
        },
    );
    let mut results = Vec::new();
    let mut problems = Vec::new();
    for (job, outcome) in jobs.into_iter().zip(outcomes) {
        match outcome {
            Ok(outcome) => results.push(RunResult {
                selection: job.selection,
                outcome,
            }),
            Err(problem) => problems.push(problem),
        }
    }
    if problems.is_empty() {
        Ok(results)
    } else {
        Err(Fatal(problems))
    }
}

fn run_one(work: &Work<'_>) -> std::result::Result<Outcome, String> {
    match work {
        Work::BuiltIn {
            tool,
            root,
            files,
            all_files,
        } => Ok(builtin::run(*tool, root, files, all_files)),
        Work::Process {
            argv,
            directory,
            env,
            fails_on_output,
        } => {
            let Some((program, args)) = argv.split_first() else {
                return Err("a command is empty".to_owned());
            };
            let executable = resolve_program(program, env);
            Command::new(&executable)
                .args(args)
                .current_dir(directory)
                .envs(env.iter().map(|(name, value)| (name, value)))
                .output()
                .map(|output| Outcome {
                    passed: output.status.success()
                        && (!*fails_on_output || output.stdout.is_empty()),
                    stdout: output.stdout,
                    stderr: output.stderr,
                })
                .map_err(|error| format!("cannot run {}: {error}", program.to_string_lossy()))
        }
    }
}

/// Resolves `program` against any `PATH` entry in `env`, because `posix_spawnp` searches
/// the parent process's `PATH` rather than the child's overridden environment.
pub(crate) fn resolve_program(program: &OsStr, env: &[(String, OsString)]) -> OsString {
    if Path::new(program).components().count() > 1 {
        return program.to_os_string();
    }
    let Some((_, path)) = env.iter().rev().find(|(key, _)| key == "PATH") else {
        return program.to_os_string();
    };
    for directory in std::env::split_paths(path) {
        let candidate = directory.join(program);
        if candidate
            .metadata()
            .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        {
            return candidate.into_os_string();
        }
    }
    program.to_os_string()
}
