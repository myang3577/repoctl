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
use crate::tools::{Source, TOOLS, Tool};
use crate::{config, files, hook, report, run};

/// Runs the command in `args` and returns the exit status. Output goes to `out`.
pub(crate) fn run(args: &[String], out: &mut impl Write) -> Result<ExitCode> {
    match cli::parse(args)? {
        Command::Help => writeln!(out, "{}", cli::USAGE)?,
        Command::Version => writeln!(out, "repoctl {}", env!("CARGO_PKG_VERSION"))?,
        Command::Tools { all: true } => list_all(TOOLS, out)?,
        Command::Tools { all: false } => {
            let inputs = Inputs::load(TOOLS, &files::root()?)?;
            list_selected(TOOLS, &inputs.files, &inputs.exceptions, out)?;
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
            Source::Managed { package, version } => {
                writeln!(out, "{} {package} {version}", tool.name)?;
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
    files: &[PathBuf],
    exceptions: &Exceptions,
    out: &mut impl Write,
) -> Result<()> {
    for selection in select(tools, files, exceptions)? {
        let version = match &selection.tool.source {
            Source::Managed { version, .. } => version,
            Source::BuiltIn(_) => "built in",
        };
        writeln!(
            out,
            "{}: {version}, {} files ({})",
            selection.tool.name,
            selection.files.len(),
            selection.matched.join(", ")
        )?;
    }
    Ok(())
}

/// Runs the check command of each selected tool. Returns true when a check failed.
/// With no selected tool it prints nothing. With `staged`, the tools get the files of the
/// next commit. The drift check, the check for other config files, and `all_files` of
/// structlint use the full list, because they check the state of the repository.
fn check(tools: &[Tool], root: &Path, staged: bool, out: &mut impl Write) -> Result<bool> {
    let Inputs { files, exceptions } = Inputs::load(tools, root)?;
    let rendered = config::render_all(tools, &exceptions)?;
    let all_selections = select(tools, &files, &exceptions)?;
    if all_selections.is_empty() {
        return Ok(false);
    }
    let mut problems = config::check_drift(root, &all_selections, &rendered);
    problems.extend(config::check_others(root, &all_selections, &files));
    let staged_files;
    let selections = if staged {
        staged_files = select(tools, &files::staged(root)?, &exceptions)?;
        &staged_files
    } else {
        &all_selections
    };
    run::prepare(selections)?;
    let jobs = run::jobs(selections, run::Mode::Check, root, &files, run::limit());
    let results = run::execute(jobs, run::threads())?;
    Ok(report::print(out, &problems, selections, &results)?)
}

/// Writes the generated files, runs the fix command of each selected tool one at a
/// time, and then runs `check`. Returns true when the check failed. The output of the
/// fix commands is not printed: the check prints what remains.
fn fix(tools: &[Tool], root: &Path, out: &mut impl Write) -> Result<bool> {
    let Inputs { files, exceptions } = Inputs::load(tools, root)?;
    let rendered = config::render_all(tools, &exceptions)?;
    let selections = select(tools, &files, &exceptions)?;
    run::prepare(&selections)?;
    config::write(root, &selections, &rendered)?;
    fix_selected(&selections, root, &files)?;
    check(tools, root, false, out)
}

fn fix_selected(selections: &[Selection<'_>], root: &Path, files: &[PathBuf]) -> Result<()> {
    let jobs = run::jobs(selections, run::Mode::Fix, root, files, run::limit());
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
