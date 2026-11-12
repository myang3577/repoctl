use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::{Job, Mode, Work, batch};
use crate::error::{Fatal, Result};
use crate::select::Selection;
use crate::tools::{BuiltIn, CONFIG, ConfigPass, Scope, Source, Tool};

/// The part of a command line that is the same for each run of a tool, and the way the
/// runs get their files.
struct Command<'a> {
    selection: usize,
    tool: &'a Tool,
    root: &'a Path,
    limit: usize,
    /// The program and its arguments, up to the files.
    fixed: Vec<String>,
}

/// Builds the jobs for the selected tools, in the order of the selections. A `fix`
/// has no job for a tool that cannot fix. `limit` is the size limit of a command line. A
/// `Whole` tool that does not fit in one command line is an error.
pub(crate) fn jobs<'a>(
    selections: &'a [Selection<'a>],
    mode: Mode,
    root: &'a Path,
    all_files: &'a [PathBuf],
    limit: usize,
) -> Result<Vec<Job<'a>>> {
    let mut jobs = Vec::new();
    for (index, selection) in selections.iter().enumerate() {
        let tool = selection.tool;
        let command = match mode {
            Mode::Check => Some(tool.check),
            Mode::Fix => tool.fix,
        };
        let Some(command) = command else { continue };
        if let Source::BuiltIn(built_in) = &tool.source {
            jobs.push(built_in_job(index, selection, *built_in, root, all_files));
            continue;
        }
        let mut fixed = launcher(&tool.source);
        fixed.extend(command_with_config(tool, command));
        let command = Command {
            selection: index,
            tool,
            root,
            limit,
            fixed,
        };
        jobs.extend(process_jobs(&command, selection)?);
    }
    Ok(jobs)
}

fn built_in_job<'a>(
    index: usize,
    selection: &'a Selection<'a>,
    tool: BuiltIn,
    root: &'a Path,
    all_files: &'a [PathBuf],
) -> Job<'a> {
    Job {
        selection: index,
        detail: format!("{} files", selection.files.len()),
        work: Work::BuiltIn {
            tool,
            root,
            files: &selection.files,
            all_files,
        },
    }
}

/// The start of the command line of a tool that runs as a program.
pub(super) fn launcher(source: &Source) -> Vec<String> {
    let mut parts = vec!["mise".to_owned(), "x".to_owned()];
    match source {
        Source::Managed {
            package,
            version,
            runtime,
        } => {
            parts.extend(
                runtime
                    .iter()
                    .map(|package| format!("{}@{}", package.name, package.version)),
            );
            parts.push(format!("{package}@{version}"));
        }
        Source::Project { .. } => {}
        Source::BuiltIn(_) => return Vec::new(),
    }
    parts.push("--".to_owned());
    parts
}

fn process_jobs<'a>(command: &Command<'_>, selection: &Selection<'_>) -> Result<Vec<Job<'a>>> {
    let tool = command.tool;
    let fixed_cost: usize = command
        .fixed
        .iter()
        .map(|part| batch::cost(part.as_ref()))
        .sum();
    let process = |directory: PathBuf, arguments: &[&str], files: &[PathBuf]| {
        let argv = command
            .fixed
            .iter()
            .map(OsString::from)
            .chain(arguments.iter().map(OsString::from))
            .chain(files.iter().map(|file| {
                let mut argument = OsString::from(tool.prefix);
                argument.push(file.as_os_str());
                argument
            }))
            .collect();
        let env = match tool.config.as_ref().map(|config| &config.pass) {
            Some(ConfigPass::Env(name)) => vec![((*name).to_owned(), directory.clone().into())],
            _ => Vec::new(),
        };
        (argv, directory, env)
    };
    let job = |detail: String, (argv, directory, env)| Job {
        selection: command.selection,
        detail,
        work: Work::Process {
            argv,
            directory,
            env,
            fails_on_output: tool.fails_on_output,
        },
    };
    let root = command.root;
    let prefix_cost = tool.prefix.len();
    let mut jobs = Vec::new();
    match &tool.scope {
        Scope::Files => {
            for files in batch::split(fixed_cost, prefix_cost, &selection.files, command.limit) {
                jobs.push(job(
                    format!("{} files", files.len()),
                    process(root.to_path_buf(), &[], files),
                ));
            }
        }
        Scope::EachFile => {
            for file in &selection.files {
                jobs.push(job(
                    "1 files".to_owned(),
                    process(root.to_path_buf(), &[], std::slice::from_ref(file)),
                ));
            }
        }
        Scope::Whole => {
            let size: usize = selection
                .files
                .iter()
                .map(|file| batch::cost(file.as_os_str()) + prefix_cost)
                .sum();
            if fixed_cost + size > command.limit {
                return Err(Fatal::one(format!(
                    "{} needs all its {} files in one run, and they do not fit in one command \
                     line",
                    tool.name,
                    selection.files.len()
                )));
            }
            jobs.push(job(
                format!("{} files", selection.files.len()),
                process(root.to_path_buf(), &[], &selection.files),
            ));
        }
        Scope::Directory { .. } => {
            for (directory, arguments) in selection.directories.iter().zip(&selection.arguments) {
                let shown = if directory.as_os_str().is_empty() {
                    ".".to_owned()
                } else {
                    directory.display().to_string()
                };
                let working = root.join(directory);
                let extra: Vec<PathBuf> = tool
                    .optional_paths
                    .iter()
                    .filter(|path| working.join(path).is_dir())
                    .map(PathBuf::from)
                    .collect();
                jobs.push(job(shown, process(working, arguments, &extra)));
            }
        }
    }
    Ok(jobs)
}

/// Replaces the placeholder with the flag and the path of the generated config file.
fn command_with_config(tool: &Tool, command: &[&str]) -> Vec<String> {
    let mut parts = Vec::new();
    for part in command {
        match (&tool.config, *part == CONFIG) {
            (Some(config), true) => {
                if let ConfigPass::Flag(flag) = config.pass {
                    parts.push(flag.to_owned());
                }
                parts.push(config.path.to_owned());
            }
            _ => parts.push((*part).to_owned()),
        }
    }
    parts
}
