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
  tools          List the selected tools, their versions, and why each is selected
  tools --all    List all tools of the table, one line for each tool
  hook install   Write the pre-commit hook, which runs check --staged

Options:
  -h, --help     Print this help
  -V, --version  Print the version

Exit status: 0 if all tools passed, 1 if a tool failed, 2 if repoctl cannot run.";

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
