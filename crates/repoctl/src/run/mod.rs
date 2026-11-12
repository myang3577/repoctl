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

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::{Fatal, Result};
use crate::tools::BuiltIn;

pub(crate) use batch::limit;
pub(crate) use jobs::jobs;
pub(crate) use mise::prepare;
pub(crate) use pool::threads;

/// The command of a tool to run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// The `check` command. It changes no file.
    Check,
    /// The `fix` command.
    Fix,
}

/// One run of a tool: one batch of files, or one in-process check.
pub(crate) struct Job<'a> {
    /// The index of the tool in the selections.
    pub(crate) selection: usize,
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

/// An outcome with the job that made it.
pub(crate) struct RunResult {
    pub(crate) selection: usize,
    pub(crate) detail: String,
    pub(crate) outcome: Outcome,
}

/// Runs the jobs on at most `threads` threads. The results are in the order of `jobs`.
/// A program that cannot start is an error of repoctl, not a failure of the tool.
pub(crate) fn execute(jobs: Vec<Job<'_>>, threads: usize) -> Result<Vec<RunResult>> {
    let outcomes = pool::map(&jobs, threads, |job| run_one(&job.work));
    let mut results = Vec::new();
    let mut problems = Vec::new();
    for (job, outcome) in jobs.into_iter().zip(outcomes) {
        match outcome {
            Ok(outcome) => results.push(RunResult {
                selection: job.selection,
                detail: job.detail,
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
            Command::new(program)
                .args(args)
                .current_dir(directory)
                .envs(env.iter().map(|(name, value)| (name, value)))
                .output()
                .map(|output| Outcome {
                    passed: output.status.success()
                        && !(*fails_on_output && !output.stdout.is_empty()),
                    stdout: output.stdout,
                    stderr: output.stderr,
                })
                .map_err(|error| format!("cannot run {}: {error}", program.to_string_lossy()))
        }
    }
}
