//! Opinionated structure checks for Rust, Python, JavaScript, and TypeScript source files.
//!
//! The limits are fixed. There is no configuration and no way to suppress a result.

mod attributes;
mod checks;
mod diagnostic;
mod discover;
mod error;
mod lang;
mod limits;
mod source;

use std::path::{Path, PathBuf};

pub use diagnostic::{Diagnostic, Rule};
pub use error::Error;
pub use source::FunctionMeasure;

use lang::Language;
use limits::LIMITS;
use source::Source;

/// Checks all supported source files under `roots` and returns sorted diagnostics.
///
/// # Errors
///
/// Returns an error when a path cannot be walked or a file cannot be read or parsed.
pub fn check_paths(roots: &[PathBuf]) -> Result<Vec<Diagnostic>, Error> {
    let files = discover::source_files(roots)?;
    let mut diagnostics = Vec::new();
    for (path, language) in &files {
        let text = std::fs::read_to_string(path).map_err(|source| Error::Read {
            path: path.clone(),
            source,
        })?;
        let source = Source::parse(&text, *language)?;
        checks::check_file(path, &source, &LIMITS, &mut diagnostics);
    }
    let paths: Vec<&Path> = files.iter().map(|(path, _)| path.as_path()).collect();
    checks::directory_size::check(roots, &paths, &LIMITS, &mut diagnostics);
    diagnostics.sort();
    Ok(diagnostics)
}

/// Checks the text of one file. The extension of `path` selects the language.
///
/// # Errors
///
/// Returns an error when the extension is not supported or the grammar cannot load.
pub fn check_source(path: &Path, text: &str) -> Result<Vec<Diagnostic>, Error> {
    let source = Source::parse(text, language_of(path)?)?;
    let mut diagnostics = Vec::new();
    checks::check_file(path, &source, &LIMITS, &mut diagnostics);
    diagnostics.sort();
    Ok(diagnostics)
}

/// Measures each outermost function in the text of one file.
///
/// # Errors
///
/// Returns an error when the extension is not supported or the grammar cannot load.
pub fn measure_functions(path: &Path, text: &str) -> Result<Vec<FunctionMeasure>, Error> {
    Ok(Source::parse(text, language_of(path)?)?.measure_functions())
}

fn language_of(path: &Path) -> Result<Language, Error> {
    Language::from_path(path).ok_or_else(|| Error::UnsupportedLanguage(path.to_path_buf()))
}
