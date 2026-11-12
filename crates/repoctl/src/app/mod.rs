//! The commands.

#[cfg(test)]
mod tests;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::cli::{self, Command};
use crate::error::Result;
use crate::exceptions::{self, Exceptions};
use crate::select::{Selection, select};
use crate::tools::{
    Coverage, LANGUAGES, Language, ProjectCheck, Scope, Source, TOOLS, Tool, check_covered,
    detected,
};
use crate::{config, files, hook, lints, report, run, tsconfig};

/// Runs the command in `args` and returns the exit status. Output goes to `out`.
pub(crate) fn run(args: &[String], out: &mut impl Write) -> Result<ExitCode> {
    match cli::parse(args)? {
        Command::Help => writeln!(out, "{}", cli::USAGE)?,
        Command::Version => writeln!(out, "repoctl {}", env!("CARGO_PKG_VERSION"))?,
        Command::Tools { all: true } => list_all(TOOLS, out)?,
        Command::Tools { all: false } => {
            let root = files::root()?;
            let inputs = Inputs::load(TOOLS, &root)?;
            list_selected(TOOLS, &root, &inputs.files, &inputs.exceptions, out)?;
        }
        Command::Check { staged } => {
            return Ok(exit_code(check(
                TOOLS,
                LANGUAGES,
                &files::root()?,
                staged,
                out,
            )?));
        }
        Command::Fix => return Ok(exit_code(fix(TOOLS, LANGUAGES, &files::root()?, out)?)),
        Command::HookInstall => hook::install(out)?,
    }
    Ok(ExitCode::SUCCESS)
}

fn list_all(tools: &[Tool], out: &mut impl Write) -> Result<()> {
    for tool in tools {
        match &tool.source {
            Source::Managed {
                package,
                version,
                runtime,
            } => {
                writeln!(out, "{} {package} {version}", tool.name)?;
                for runtime in *runtime {
                    writeln!(
                        out,
                        "{}:{} {} {}",
                        tool.name, runtime.name, runtime.name, runtime.version
                    )?;
                }
            }
            Source::Project { pinned, .. } => {
                writeln!(out, "{} project", tool.name)?;
                for package in *pinned {
                    writeln!(
                        out,
                        "{}:{} {} {}",
                        tool.name, package.name, package.name, package.version
                    )?;
                }
            }
            Source::BuiltIn(_) => writeln!(out, "{}", tool.name)?,
        }
    }
    Ok(())
}

/// The full file list of the repository and the validated exception file.
struct Inputs {
    files: Vec<PathBuf>,
    exceptions: Exceptions,
}

impl Inputs {
    fn load(tools: &[Tool], root: &Path) -> Result<Self> {
        let files = files::discover(root)?;
        let exceptions = exceptions::load(root)?;
        exceptions::validate(&exceptions, tools, &files)?;
        Ok(Self { files, exceptions })
    }
}

fn list_selected(
    tools: &[Tool],
    root: &Path,
    files: &[PathBuf],
    exceptions: &Exceptions,
    out: &mut impl Write,
) -> Result<()> {
    for selection in select(tools, files, files, root, exceptions)? {
        let version = match &selection.tool.source {
            Source::Managed { version, .. } => version,
            Source::Project { .. } => "project",
            Source::BuiltIn(_) => "built in",
        };
        let (count, unit) = match selection.tool.scope {
            Scope::Directory { .. } => (selection.directories.len(), "directories"),
            _ => (selection.files.len(), "files"),
        };
        writeln!(
            out,
            "{}: {version}, {count} {unit} ({})",
            selection.tool.name,
            selection.matched.join(", ")
        )?;
    }
    for language in detected(files)? {
        for (category, coverage) in language.categories() {
            match coverage {
                Coverage::Tools(names) => {
                    writeln!(out, "{}: {category}: {}", language.name, names.join(", "))?;
                }
                Coverage::NotApplicable { reason } => {
                    writeln!(
                        out,
                        "{}: {category}: not applicable ({reason})",
                        language.name
                    )?;
                }
            }
        }
    }
    Ok(())
}

/// Runs the check command of each selected tool. Returns true when a check failed.
/// With no selected tool it prints nothing. With `staged`, the tools get the files of the
/// next commit. The drift check, the check for other config files, and `all_files` of
/// structlint use the full list, because they check the state of the repository.
fn check(
    tools: &[Tool],
    languages: &[Language],
    root: &Path,
    staged: bool,
    out: &mut impl Write,
) -> Result<bool> {
    let Inputs { files, exceptions } = Inputs::load(tools, root)?;
    let rendered = config::render_all(tools, &exceptions)?;
    let staged_files = if staged {
        Some(files::staged(root)?)
    } else {
        None
    };
    check_covered(languages, staged_files.as_deref().unwrap_or(&files))?;
    let all_selections = select(tools, &files, &files, root, &exceptions)?;
    if all_selections.is_empty() {
        return Ok(false);
    }
    let mut problems = config::check_drift(root, &all_selections, &rendered);
    problems.extend(config::check_others(root, &all_selections, &files));
    let staged_selections;
    let selections = if let Some(listed) = &staged_files {
        staged_selections = select(tools, listed, &files, root, &exceptions)?;
        &staged_selections
    } else {
        &all_selections
    };
    run::prepare(selections, root)?;
    for selection in selections {
        match selection.tool.project_check {
            Some(ProjectCheck::CargoLints) => problems.extend(lints::check(root, selection)?),
            Some(ProjectCheck::TsConfig) => problems.extend(tsconfig::check(root, selection)?),
            None => {}
        }
    }
    let jobs = run::jobs(selections, run::Mode::Check, root, &files, run::limit())?;
    let results = run::execute(jobs, run::threads())?;
    Ok(report::print(out, &problems, selections, &results)?)
}

/// Writes the generated files, runs the fix command of each selected tool one at a
/// time, and then runs `check`. Returns true when the check failed. The output of the
/// fix commands is not printed: the check prints what remains.
fn fix(tools: &[Tool], languages: &[Language], root: &Path, out: &mut impl Write) -> Result<bool> {
    let Inputs { files, exceptions } = Inputs::load(tools, root)?;
    check_covered(languages, &files)?;
    let rendered = config::render_all(tools, &exceptions)?;
    let selections = select(tools, &files, &files, root, &exceptions)?;
    run::prepare(&selections, root)?;
    config::write(root, &selections, &rendered)?;
    fix_selected(&selections, root, &files)?;
    check(tools, languages, root, false, out)
}

fn fix_selected(selections: &[Selection<'_>], root: &Path, files: &[PathBuf]) -> Result<()> {
    let jobs = run::jobs(selections, run::Mode::Fix, root, files, run::limit())?;
    run::execute(jobs, 1)?;
    Ok(())
}

const fn exit_code(failed: bool) -> ExitCode {
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
