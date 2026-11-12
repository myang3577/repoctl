use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::{Job, Mode, Work, batch};
use crate::select::Selection;
use crate::tools::{CONFIG, Source, Tool};

/// Builds the jobs for the selected tools, in the order of the selections. A `fix`
/// has no job for a tool that cannot fix. `limit` is the size limit of a command line.
pub(crate) fn jobs<'a>(
    selections: &'a [Selection<'a>],
    mode: Mode,
    root: &'a Path,
    all_files: &'a [PathBuf],
    limit: usize,
) -> Vec<Job<'a>> {
    let mut jobs = Vec::new();
    for (index, selection) in selections.iter().enumerate() {
        let tool = selection.tool;
        let command = match mode {
            Mode::Check => Some(tool.check),
            Mode::Fix => tool.fix,
        };
        let Some(command) = command else { continue };
        match &tool.source {
            Source::BuiltIn(built_in) => jobs.push(Job {
                selection: index,
                detail: format!("{} files", selection.files.len()),
                work: Work::BuiltIn {
                    tool: *built_in,
                    root,
                    files: &selection.files,
                    all_files,
                },
            }),
            Source::Managed { package, version } => {
                let mut fixed = vec![
                    "mise".to_owned(),
                    "x".to_owned(),
                    format!("{package}@{version}"),
                    "--".to_owned(),
                ];
                fixed.extend(command_with_config(tool, command));
                let fixed_cost: usize = fixed.iter().map(|part| batch::cost(part.as_ref())).sum();
                for files in batch::split(fixed_cost, &selection.files, limit) {
                    let argv = fixed
                        .iter()
                        .map(OsString::from)
                        .chain(files.iter().map(|file| file.as_os_str().to_owned()))
                        .collect();
                    jobs.push(Job {
                        selection: index,
                        detail: format!("{} files", files.len()),
                        work: Work::Process {
                            argv,
                            directory: root.to_path_buf(),
                        },
                    });
                }
            }
        }
    }
    jobs
}

/// Replaces the placeholder with the flag and the path of the generated config file.
fn command_with_config(tool: &Tool, command: &[&str]) -> Vec<String> {
    let mut parts = Vec::new();
    for part in command {
        match (&tool.config, *part == CONFIG) {
            (Some(config), true) => {
                parts.push(config.flag.to_owned());
                parts.push(config.path.to_owned());
            }
            _ => parts.push((*part).to_owned()),
        }
    }
    parts
}
