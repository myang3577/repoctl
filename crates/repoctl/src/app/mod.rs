//! The commands.

#[cfg(test)]
mod tests;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::cli::{self, Command};
use crate::config::Rendered;
use crate::error::Result;
use crate::exceptions::{self, Exceptions};
use crate::report::{Output, Reporter, Status};
use crate::select::{Selection, select};
use crate::tools::{Coverage, ProjectCheck, Scope, Source, TOOLS, Tool, detected};
use crate::{config, files, hook, lints, python, run, tsconfig};

/// Runs the command in `args` and returns the exit status. Output goes to `out`.
pub(crate) fn run(args: &[String], out: &mut impl Output) -> Result<ExitCode> {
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
            return Ok(exit_code(check(TOOLS, &files::root()?, staged, out)?));
        }
        Command::Fix => return Ok(exit_code(fix(TOOLS, &files::root()?, out)?)),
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
    /// The generated content of each tool. It depends on the exceptions, on the
    /// dependencies of the project, for the library profiles, and on its Python projects.
    rendered: Rendered,
}

impl Inputs {
    fn load(tools: &[Tool], root: &Path) -> Result<Self> {
        let files = files::discover(root)?;
        let exceptions = exceptions::load(root)?;
        exceptions::validate(&exceptions, tools, &files)?;
        let dependencies = config::dependencies(root, &files);
        let python = python::projects(root, &files);
        let rendered = config::render_all(tools, &exceptions, &dependencies, &python)?;
        Ok(Self {
            files,
            exceptions,
            rendered,
        })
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
                Coverage::NotCovered { reason } => {
                    writeln!(out, "{}: {category}: not covered ({reason})", language.name)?;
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
fn check(tools: &[Tool], root: &Path, staged: bool, out: &mut impl Output) -> Result<bool> {
    let Inputs {
        files,
        exceptions,
        rendered,
    } = Inputs::load(tools, root)?;
    let staged_files = if staged {
        Some(files::staged(root)?)
    } else {
        None
    };
    let all_selections = select(tools, &files, &files, root, &exceptions)?;
    if all_selections.is_empty() {
        return Ok(false);
    }
    let mut problems = config::check_drift(root, &all_selections, &rendered, &files);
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
    let scan = if staged {
        run::Scan::Staged
    } else {
        run::Scan::Full(files::commits(root)?)
    };
    let jobs = run::jobs(
        selections,
        run::Mode::Check,
        root,
        &files,
        run::limit(),
        &scan,
    )?;
    let mut totals = vec![0; selections.len()];
    for job in &jobs {
        totals[job.selection] += 1;
    }
    let mut reporter = Reporter::new(out, &problems, selections, &totals)?;
    let results = run::execute(jobs, run::threads(), |event| reporter.event(event))?;
    Ok(reporter.finish(&results)?)
}

/// Writes the generated files, runs the fix command of each selected tool one at a
/// time, and then runs `check`. Returns true when the check failed. The output of the
/// fix commands is not printed: the check prints what remains.
fn fix(tools: &[Tool], root: &Path, out: &mut impl Output) -> Result<bool> {
    let Inputs {
        files,
        exceptions,
        rendered,
    } = Inputs::load(tools, root)?;
    let selections = select(tools, &files, &files, root, &exceptions)?;
    run::prepare(&selections, root)?;
    config::write(root, &selections, &rendered, &files)?;
    fix_selected(&selections, root, &files, out)?;
    check(tools, root, false, out)
}

fn fix_selected(
    selections: &[Selection<'_>],
    root: &Path,
    files: &[PathBuf],
    out: &mut impl Output,
) -> Result<()> {
    let mut status = Status::new(out, selections);
    // No tool with a `Repository` scope can fix, so this scan is not used.
    let scan = run::Scan::Staged;
    let jobs = run::jobs(selections, run::Mode::Fix, root, files, run::limit(), &scan)?;
    run::execute(jobs, 1, |event| status.event(event))?;
    // Lint fixes can change layout after the first formatter pass.
    let mut formatting = run::jobs(selections, run::Mode::Fix, root, files, run::limit(), &scan)?;
    formatting.retain(|job| crate::tools::formatter(selections[job.selection].tool.name));
    run::execute(formatting, 1, |event| status.event(event))?;
    Ok(status.finish()?)
}

const fn exit_code(failed: bool) -> ExitCode {
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
