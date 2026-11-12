//! Generated config files: the drift check, the write, and the check for other config files.

mod others;

#[cfg(test)]
mod tests;

use std::fs;
use std::path::Path;

use crate::error::{Fatal, Result};
use crate::select::Selection;

pub(crate) use others::check_others;

/// Returns one problem for each generated file that is missing or that differs from
/// the embedded content.
pub(crate) fn check_drift(root: &Path, selections: &[Selection<'_>]) -> Vec<String> {
    let mut problems = Vec::new();
    for selection in selections {
        let Some(config) = &selection.tool.config else {
            continue;
        };
        let name = selection.tool.name;
        match fs::read_to_string(root.join(config.path)) {
            Ok(text) if lf(&text) == lf(config.content) => {}
            Ok(_) => problems.push(format!(
                "{} differs from the generated file of {name}. Run `repoctl fix`.",
                config.path
            )),
            Err(_) => problems.push(format!(
                "{} is missing. It is the generated file of {name}. Run `repoctl fix`.",
                config.path
            )),
        }
    }
    problems
}

/// Writes the generated file of each selected tool that has one.
pub(crate) fn write(root: &Path, selections: &[Selection<'_>]) -> Result<()> {
    for selection in selections {
        let Some(config) = &selection.tool.config else {
            continue;
        };
        fs::write(root.join(config.path), lf(config.content))
            .map_err(|error| Fatal::one(format!("cannot write {}: {error}", config.path)))?;
    }
    Ok(())
}

/// A Git checkout on Windows can change the line endings of a file, also of the
/// embedded content. The generated files always have LF.
fn lf(text: &str) -> String {
    text.replace("\r\n", "\n")
}
