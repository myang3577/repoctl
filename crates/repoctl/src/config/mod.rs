//! Generated config files: the drift check, the write, and the check for other config files.

mod merge;
mod others;
mod render;
mod render_json;

#[cfg(test)]
mod extension_tests;
#[cfg(test)]
mod render_json_tests;
#[cfg(test)]
mod render_tests;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::error::{Fatal, Result};
use crate::exceptions::Exceptions;
use crate::select::Selection;
use crate::tools::Tool;

pub(crate) use others::check_others;

/// The generated content of each tool that has a config, by tool name.
pub(crate) type Rendered = HashMap<&'static str, String>;

/// Builds the generated content of each tool that has a config: the embedded content
/// and the `rules` entries of the exception file, with LF line endings.
pub(crate) fn render_all(tools: &[Tool], exceptions: &Exceptions) -> Result<Rendered> {
    let mut rendered = Rendered::new();
    for tool in tools {
        let Some(config) = &tool.config else { continue };
        rendered.insert(tool.name, lf(&render::render(tool, config, exceptions)?));
    }
    Ok(rendered)
}

/// Returns one problem for each generated file that is missing or that differs from
/// the generated content.
pub(crate) fn check_drift(
    root: &Path,
    selections: &[Selection<'_>],
    rendered: &Rendered,
) -> Vec<String> {
    let mut problems = Vec::new();
    for selection in selections {
        let name = selection.tool.name;
        for path in selection.config_files() {
            let shown = path.display();
            match fs::read_to_string(root.join(&path)) {
                Ok(text) if lf(&text) == rendered[name] => {}
                Ok(_) => problems.push(format!(
                    "{shown} differs from the generated file of {name}. Run `repoctl fix`."
                )),
                Err(_) => problems.push(format!(
                    "{shown} is missing. It is the generated file of {name}. Run `repoctl fix`."
                )),
            }
        }
    }
    problems
}

/// Writes the generated file of each selected tool that has one.
pub(crate) fn write(root: &Path, selections: &[Selection<'_>], rendered: &Rendered) -> Result<()> {
    for selection in selections {
        for path in selection.config_files() {
            fs::write(root.join(&path), &rendered[selection.tool.name])
                .map_err(|error| Fatal::one(format!("cannot write {}: {error}", path.display())))?;
        }
    }
    Ok(())
}

/// A Git checkout on Windows can change the line endings of a file, also of the
/// embedded content. The generated files always have LF.
fn lf(text: &str) -> String {
    text.replace("\r\n", "\n")
}
