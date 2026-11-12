//! The commands.

#[cfg(test)]
mod tests;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::cli::{self, Command};
use crate::error::Result;
use crate::select::{Selection, select};
use crate::tools::{Source, TOOLS, Tool};
use crate::{config, files, report, run};

/// Runs the command in `args` and returns the exit status. Output goes to `out`.
pub(crate) fn run(args: &[String], out: &mut impl Write) -> Result<ExitCode> {
    match cli::parse(args)? {
        Command::Help => writeln!(out, "{}", cli::USAGE)?,
        Command::Version => writeln!(out, "repoctl {}", env!("CARGO_PKG_VERSION"))?,
        Command::Tools { all: true } => list_all(TOOLS, out)?,
        Command::Tools { all: false } => {
            let root = files::root()?;
            list_selected(TOOLS, &files::discover(&root)?, out)?;
        }
        Command::Check => return Ok(exit_code(check(TOOLS, &files::root()?, out)?)),
        Command::Fix => return Ok(exit_code(fix(TOOLS, &files::root()?, out)?)),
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

fn list_selected(tools: &[Tool], files: &[PathBuf], out: &mut impl Write) -> Result<()> {
    for selection in select(tools, files)? {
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
/// With no selected tool it prints nothing.
fn check(tools: &[Tool], root: &Path, out: &mut impl Write) -> Result<bool> {
    let files = files::discover(root)?;
    let selections = select(tools, &files)?;
    if selections.is_empty() {
        return Ok(false);
    }
    run::prepare(&selections)?;
    let mut problems = config::check_drift(root, &selections);
    problems.extend(config::check_others(root, &selections, &files));
    let jobs = run::jobs(&selections, run::Mode::Check, root, &files, run::limit());
    let results = run::execute(jobs, run::threads())?;
    Ok(report::print(out, &problems, &selections, &results)?)
}

/// Writes the generated files, runs the fix command of each selected tool one at a
/// time, and then runs `check`. Returns true when the check failed. The output of the
/// fix commands is not printed: the check prints what remains.
fn fix(tools: &[Tool], root: &Path, out: &mut impl Write) -> Result<bool> {
    let files = files::discover(root)?;
    let selections = select(tools, &files)?;
    run::prepare(&selections)?;
    config::write(root, &selections)?;
    fix_selected(&selections, root, &files)?;
    check(tools, root, out)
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
