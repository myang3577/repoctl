//! Opinionated structure checks for Rust, Go, Python, JavaScript, and TypeScript source files.
//!
//! The limits are fixed. There is no configuration and no way to suppress a result.

#[cfg(feature = "walk")]
mod attributes;
mod checks;
mod diagnostic;
#[cfg(feature = "walk")]
mod discover;
mod error;
mod lang;
mod limits;
mod source;

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::num::NonZero;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use tree_sitter::Parser;

pub use diagnostic::{Diagnostic, Rule};
pub use error::Error;
pub use source::FunctionMeasure;

/// All file extensions checked by `structlint`.
pub const EXTENSIONS: &[&str] = lang::EXTENSIONS;

use lang::Language;
use limits::LIMITS;
use source::Source;

/// Checks all supported source files under `roots` and returns sorted diagnostics.
///
/// # Errors
///
/// Returns an error when a path cannot be walked or a file cannot be read or parsed.
#[cfg(feature = "walk")]
pub fn check_paths(roots: &[PathBuf]) -> Result<Vec<Diagnostic>, Error> {
    let files = discover::source_files(roots)?;
    let items: Vec<(&Path, &Path, Language)> = files
        .iter()
        .map(|(path, language)| (path.as_path(), path.as_path(), *language))
        .collect();
    let mut diagnostics = check_each(&items)?;
    let paths: Vec<&Path> = files.iter().map(|(path, _)| path.as_path()).collect();
    checks::directory_size::check(roots, &paths, &LIMITS, &mut diagnostics);
    diagnostics.sort();
    Ok(diagnostics)
}

/// Checks the supported source files in `files`, and returns sorted diagnostics.
///
/// All paths are relative to `root`, and so are the paths of the diagnostics. A path
/// with an unsupported extension is skipped. The `directory-size` rule runs on each
/// directory that contains a path of `files`, and it counts the entries in `all_files`.
///
/// # Errors
///
/// Returns an error when a file cannot be read or parsed.
pub fn check_files(
    root: &Path,
    files: &[PathBuf],
    all_files: &[PathBuf],
) -> Result<Vec<Diagnostic>, Error> {
    let full_paths: Vec<(PathBuf, &Path, Language)> = files
        .iter()
        .filter_map(|path| Some((root.join(path), path.as_path(), Language::from_path(path)?)))
        .collect();
    let items: Vec<(&Path, &Path, Language)> = full_paths
        .iter()
        .map(|(full, path, language)| (full.as_path(), *path, *language))
        .collect();
    let mut diagnostics = check_each(&items)?;
    let changed: Vec<&Path> = files.iter().map(PathBuf::as_path).collect();
    let supported: Vec<&Path> = all_files
        .iter()
        .filter(|path| Language::from_path(path).is_some())
        .map(PathBuf::as_path)
        .collect();
    checks::directory_size::check_changed(&changed, &supported, &LIMITS, &mut diagnostics);
    diagnostics.sort();
    Ok(diagnostics)
}

/// Formats diagnostics followed by deduplicated `help:` lines for each triggered rule.
#[must_use]
pub fn format_diagnostics(diagnostics: &[Diagnostic]) -> String {
    let mut out = String::new();
    for diagnostic in diagnostics {
        let _ = writeln!(out, "{diagnostic}");
    }
    let rules: BTreeSet<Rule> = diagnostics
        .iter()
        .map(|diagnostic| diagnostic.rule)
        .collect();
    for rule in rules {
        let _ = writeln!(out, "help: {rule}: {}", rule.help());
    }
    out
}

/// Formats diagnostics, `help:` lines, and the `structlint: N problems` summary line.
#[must_use]
pub fn format_report(diagnostics: &[Diagnostic]) -> String {
    if diagnostics.is_empty() {
        return String::new();
    }
    let mut out = format_diagnostics(diagnostics);
    let _ = writeln!(out, "structlint: {} problems", diagnostics.len());
    out
}

/// Reads, parses, and checks each `(path to read, path to show, language)` entry in parallel,
/// reusing one tree-sitter parser per worker thread.
fn check_each(items: &[(&Path, &Path, Language)]) -> Result<Vec<Diagnostic>, Error> {
    if items.len() <= 1 {
        return check_worker(items, &AtomicUsize::new(0));
    }
    let threads = thread::available_parallelism()
        .map_or(1, NonZero::get)
        .min(items.len());
    let next = AtomicUsize::new(0);
    let chunks: Vec<Result<Vec<Diagnostic>, Error>> = thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| scope.spawn(|| check_worker(items, &next)))
            .collect();
        handles
            .into_iter()
            .filter_map(|handle| handle.join().ok())
            .collect()
    });
    let mut diagnostics = Vec::new();
    for chunk in chunks {
        diagnostics.extend(chunk?);
    }
    Ok(diagnostics)
}

fn check_worker(
    items: &[(&Path, &Path, Language)],
    next: &AtomicUsize,
) -> Result<Vec<Diagnostic>, Error> {
    let mut parser = Parser::new();
    let mut current = None;
    let mut diagnostics = Vec::new();
    loop {
        let index = next.fetch_add(1, Ordering::Relaxed);
        let Some(&(read, shown, language)) = items.get(index) else {
            return Ok(diagnostics);
        };
        let text = std::fs::read_to_string(read).map_err(|source| Error::Read {
            path: read.to_path_buf(),
            source,
        })?;
        let source = Source::parse_with(&mut parser, &mut current, &text, language)?;
        checks::check_file(shown, &source, &LIMITS, &mut diagnostics);
    }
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
