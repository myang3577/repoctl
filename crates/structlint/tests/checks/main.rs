//! Tests for each check, run through the library API.

mod attributes;
mod comments;
mod comments_go;
mod complexity_go;
mod complexity_python;
mod complexity_rust;
mod complexity_typescript;
mod directories;
mod file_list;
mod files;
mod functions;
mod functions_go;
mod jsx;

use std::error::Error;
use std::path::Path;

use structlint::Rule;

type TestResult = Result<(), Box<dyn Error>>;

/// A diagnostic reduced to its rule and line.
type Located = (Rule, Option<usize>);

/// Returns the rule and line of each diagnostic for one file's text.
fn rules(path: &str, text: &str) -> Result<Vec<Located>, Box<dyn Error>> {
    let diagnostics = structlint::check_source(Path::new(path), text)?;
    Ok(diagnostics
        .into_iter()
        .map(|diagnostic| (diagnostic.rule, diagnostic.line))
        .collect())
}

/// Returns the cognitive complexity of each outermost function in one file's text.
fn complexities(path: &str, text: &str) -> Result<Vec<usize>, Box<dyn Error>> {
    let functions = structlint::measure_functions(Path::new(path), text)?;
    Ok(functions
        .into_iter()
        .map(|function| function.complexity)
        .collect())
}

/// Returns `count` lines made from `line`, each followed by a newline.
fn repeat_lines(line: &str, count: usize) -> String {
    format!("{line}\n").repeat(count)
}
