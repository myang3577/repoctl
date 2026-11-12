//! The `structlint` command-line interface.

use std::collections::BTreeSet;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use structlint::Rule;

const USAGE: &str = "\
Usage: structlint [PATH]...

Checks Rust, Python, JavaScript, and TypeScript files under each PATH. The default
PATH is the current directory. Files that Git ignores are skipped.

Exit status: 0 if no problems, 1 if problems, 2 on error.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(code) => code,
        Err(error) => {
            // A failed write to stderr cannot be reported anywhere else.
            let _ = writeln!(io::stderr(), "structlint: {error}");
            ExitCode::from(2)
        }
    }
}

fn run(args: &[String]) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let mut stdout = io::stdout().lock();
    match args.first().map(String::as_str) {
        Some("-h" | "--help") => {
            writeln!(stdout, "{USAGE}")?;
            return Ok(ExitCode::SUCCESS);
        }
        Some("-V" | "--version") => {
            writeln!(stdout, "structlint {}", env!("CARGO_PKG_VERSION"))?;
            return Ok(ExitCode::SUCCESS);
        }
        _ => {}
    }
    if let Some(option) = args.iter().find(|arg| arg.starts_with('-')) {
        return Err(format!("unknown option `{option}`\n\n{USAGE}").into());
    }
    let roots: Vec<PathBuf> = if args.is_empty() {
        vec![PathBuf::from(".")]
    } else {
        args.iter().map(PathBuf::from).collect()
    };
    let diagnostics = structlint::check_paths(&roots)?;
    for diagnostic in &diagnostics {
        writeln!(stdout, "{diagnostic}")?;
    }
    if diagnostics.is_empty() {
        return Ok(ExitCode::SUCCESS);
    }
    let rules: BTreeSet<Rule> = diagnostics
        .iter()
        .map(|diagnostic| diagnostic.rule)
        .collect();
    for rule in rules {
        writeln!(stdout, "help: {rule}: {}", rule.help())?;
    }
    writeln!(io::stderr(), "structlint: {} problems", diagnostics.len())?;
    Ok(ExitCode::FAILURE)
}
