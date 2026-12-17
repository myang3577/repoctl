//! Layout rules: the arguments of a `Directory` tool for one directory.

use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::{Component, Path};

use crate::error::{Fatal, Result};
use crate::tools::{Condition, Layout};

#[cfg(test)]
mod tests;

/// The arguments of the first rule that matches. `files` are the files of the directory, as
/// paths relative to the root. None when no rule matches.
pub(super) fn choose(
    layouts: &'static [Layout],
    directory: &Path,
    files: &[&Path],
    root: &Path,
) -> Result<Option<&'static [&'static str]>> {
    if layouts.is_empty() {
        return Ok(Some(&[]));
    }
    for layout in layouts {
        if holds(&layout.when, directory, files, root)? {
            return Ok(Some(layout.args));
        }
    }
    Ok(None)
}

fn holds(condition: &Condition, directory: &Path, files: &[&Path], root: &Path) -> Result<bool> {
    let go_files = files
        .iter()
        .filter(|file| file.extension().is_some_and(|extension| extension == "go"))
        .filter(|file| counts(directory, file));
    for file in go_files {
        let is_test = file
            .file_stem()
            .and_then(|stem| stem.to_str())
            .is_some_and(|stem| stem.ends_with("_test"));
        let hit = match condition {
            Condition::GoTestFile => is_test,
            Condition::GoMainPackage => !is_test && is_main_file(&root.join(file))?,
        };
        if hit {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The Go tool ignores a directory named `testdata` or `vendor`, and each file or directory
/// that starts with `.` or `_`. `file` is below `directory`.
fn counts(directory: &Path, file: &Path) -> bool {
    let relative = file.strip_prefix(directory).unwrap_or(file);
    relative.components().all(|part| match part {
        Component::Normal(name) => name.to_str().is_none_or(|name| {
            !(name.starts_with(['.', '_']) || name == "testdata" || name == "vendor")
        }),
        _ => true,
    })
}

fn is_main_file(path: &Path) -> Result<bool> {
    let read = |error: io::Error| Fatal::one(format!("cannot read {}: {error}", path.display()));
    let file = File::open(path).map_err(read)?;
    is_main_package(BufReader::new(file)).map_err(read)
}

/// Returns true when the package clause is `package main` and no `//go:build ignore` line
/// comes before it. Comments and blank lines before the clause are skipped. Other build
/// constraints are not evaluated. Reads only up to the package clause. A `main` file that
/// builds only with a tag thus selects `deadcode ./...`, which fails with `no main packages`:
/// give the file `//go:build ignore`, or move it below `testdata` or a directory named `_*`.
fn is_main_package(text: impl BufRead) -> io::Result<bool> {
    let mut before = BeforeClause::default();
    for line in text.lines() {
        if let Some(is_main) = before.line(&line?) {
            return Ok(is_main);
        }
    }
    Ok(false)
}

/// The state of the scan of the lines before the package clause.
#[derive(Default)]
struct BeforeClause {
    started: bool,
    in_block_comment: bool,
    ignored: bool,
}

impl BeforeClause {
    /// Reads one line. Returns whether the package is `main` when the line has the package
    /// clause, and None when the clause comes later.
    fn line(&mut self, line: &str) -> Option<bool> {
        let mut rest = if self.started {
            line
        } else {
            self.started = true;
            line.strip_prefix('\u{feff}').unwrap_or(line)
        };
        loop {
            if self.in_block_comment {
                rest = &rest[rest.find("*/")? + 2..];
                self.in_block_comment = false;
            }
            rest = rest.trim_start();
            if let Some(comment) = rest.strip_prefix("//") {
                self.ignored |= is_ignore_directive(comment);
                return None;
            }
            if let Some(comment) = rest.strip_prefix("/*") {
                rest = comment;
                self.in_block_comment = true;
                continue;
            }
            if rest.is_empty() {
                return None;
            }
            return Some(!self.ignored && package_name(rest) == "main");
        }
    }
}

fn is_ignore_directive(comment: &str) -> bool {
    let go_build = comment.strip_prefix("go:build").is_some_and(|expression| {
        expression.starts_with(char::is_whitespace) && expression.trim() == "ignore"
    });
    let legacy = comment
        .trim_start()
        .strip_prefix("+build")
        .is_some_and(|expression| {
            expression.starts_with(char::is_whitespace) && expression.trim() == "ignore"
        });
    go_build || legacy
}

/// The name in a package clause, or the empty string when `text` is not a package clause.
fn package_name(text: &str) -> &str {
    let Some(after) = text.strip_prefix("package") else {
        return "";
    };
    if !after.starts_with(char::is_whitespace) {
        return "";
    }
    let after = after.trim_start();
    let end = after
        .find(|character: char| !(character.is_alphanumeric() || character == '_'))
        .unwrap_or(after.len());
    &after[..end]
}
