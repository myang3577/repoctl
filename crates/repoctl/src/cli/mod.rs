//! The command line.

#[cfg(test)]
mod tests;

use crate::error::{Fatal, Result};

pub(crate) const USAGE: &str = "\
Usage: repoctl <COMMAND>

Commands:
  check          Run the check command of each selected tool. Changes no file
  check --staged The same, with the files of the next commit only
  fix            Write the generated config files, run the fix command of each
                 selected tool, then run check
  tools          List the selected tools, their versions, and why each is selected,
                 then the tools of each check for each language of the repository
  tools --all    List all tools of the table, with the pinned versions of the tools
                 that repoctl installs
  hook install   Write the pre-commit hook, which runs check --staged

Options:
  -h, --help     Print this help
  -V, --version  Print the version

Files:
  repoctl.toml   The exceptions of the project, in the repository root: [[skip]],
                 [[allow]], [[rules]], [[words]], and [[licenses]]. Each entry needs
                 a reason. An entry with a wrong key prints the allowed keys

Exit status:
  0  All selected tools passed
  1  A tool failed, or a generated config file is missing or not up to date
  2  repoctl cannot run, for example with an invalid repoctl.toml";

/// A command of repoctl.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Command {
    Help,
    Version,
    Check { staged: bool },
    Fix,
    Tools { all: bool },
    HookInstall,
}

/// Parses the arguments after the program name.
pub(crate) fn parse(args: &[String]) -> Result<Command> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["-h" | "--help"] => Ok(Command::Help),
        ["-V" | "--version"] => Ok(Command::Version),
        ["check"] => Ok(Command::Check { staged: false }),
        ["check", "--staged"] => Ok(Command::Check { staged: true }),
        ["fix", "--staged"] => Err(Fatal::one("`--staged` is valid for `check` only")),
        ["fix"] => Ok(Command::Fix),
        ["tools"] => Ok(Command::Tools { all: false }),
        ["tools", "--all"] => Ok(Command::Tools { all: true }),
        ["hook", "install"] => Ok(Command::HookInstall),
        [] => Err(Fatal::one(format!("no command\n\n{USAGE}"))),
        _ => Err(Fatal::one(format!(
            "unknown command or option `{}`\n\n{USAGE}",
            args.join(" ")
        ))),
    }
}
