//! The `repoctl` command-line interface.

mod app;
mod cli;
mod config;
mod error;
mod exceptions;
mod files;
mod hook;
mod lints;
mod python;
mod report;
mod run;
mod select;
mod tools;
mod tsconfig;

use std::io::{self, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = Vec::new();
    for arg in std::env::args_os().skip(1) {
        let Ok(text) = arg.into_string() else {
            let _ = writeln!(io::stderr(), "repoctl: an argument is not valid UTF-8");
            return ExitCode::from(2);
        };
        args.push(text);
    }
    let mut stdout = io::stdout().lock();
    match app::run(&args, &mut stdout) {
        Ok(code) => code,
        Err(fatal) => {
            // A failed write to stderr cannot be reported anywhere else.
            let _ = writeln!(io::stderr(), "repoctl: {fatal}");
            ExitCode::from(2)
        }
    }
}
