//! Generated config files: the drift check, the write, and the check for other config files.

pub(crate) mod knip;
mod merge;
mod others;
mod profiles;
mod render;
mod render_json;

#[cfg(test)]
mod extension_tests;
#[cfg(test)]
mod knip_tests;
#[cfg(test)]
mod profiles_tests;
#[cfg(test)]
mod render_json_tests;
#[cfg(test)]
mod render_tests;
#[cfg(test)]
mod shared_tests;
#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::Path;

use crate::error::{Fatal, Result};
use crate::exceptions::Exceptions;
use crate::python::Project;
use crate::select::Selection;
use crate::tools::Tool;

pub(crate) use others::check_others;
pub(crate) use profiles::dependencies;
pub(crate) use render_json::parse as parse_json;

/// The generated content of each tool that has a config, by tool name.
pub(crate) type Rendered = HashMap<&'static str, String>;

/// Builds the generated content of each tool that has a config: the embedded content
/// the library profiles of `dependencies`, the ruff settings of the `python` projects, and
/// the `rules` entries of the exception file, with LF line endings. Tools that share a config
/// path get the same content, with the rules of all of them. The generated oxlint config
/// depends on the dependency set of the project.
pub(crate) fn render_all(
    tools: &[Tool],
    exceptions: &Exceptions,
    dependencies: &BTreeSet<String>,
    python: &[Project],
) -> Result<Rendered> {
    let mut rendered = Rendered::new();
    for tool in tools {
        let Some(config) = &tool.config else { continue };
        let sharing: Vec<&str> = tools
            .iter()
            .filter(|other| other.config.as_ref().is_some_and(|c| c.path == config.path))
            .map(|other| other.name)
            .collect();
        rendered.insert(
            tool.name,
            lf(&render::render(
                tool,
                config,
                &sharing,
                exceptions,
                dependencies,
                python,
            )?),
        );
    }
    Ok(rendered)
}

/// Returns one problem for each generated file that is missing or that differs from
/// the generated content. Tools that share a path are checked one time.
pub(crate) fn check_drift(
    root: &Path,
    selections: &[Selection<'_>],
    rendered: &Rendered,
    files: &[std::path::PathBuf],
) -> Vec<String> {
    let mut problems = Vec::new();
    let mut seen = HashSet::new();
    for selection in selections {
        let name = selection.tool.name;
        for path in selection.config_files() {
            if !seen.insert(path.clone()) {
                continue;
            }
            let shown = path.display();
            let expected = match content(name, &path, rendered, files) {
                Ok(text) => text,
                Err(error) => {
                    problems.extend(error.0);
                    continue;
                }
            };
            match fs::read_to_string(root.join(&path)) {
                Ok(text) if lf(&text) == expected => {}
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

/// Writes the generated file of each selected tool that has one. Tools that share a path
/// write it one time.
pub(crate) fn write(
    root: &Path,
    selections: &[Selection<'_>],
    rendered: &Rendered,
    files: &[std::path::PathBuf],
) -> Result<()> {
    let mut seen = HashSet::new();
    for selection in selections {
        for path in selection.config_files() {
            if !seen.insert(path.clone()) {
                continue;
            }
            let expected = content(selection.tool.name, &path, rendered, files)?;
            fs::write(root.join(&path), expected.as_bytes())
                .map_err(|error| Fatal::one(format!("cannot write {}: {error}", path.display())))?;
        }
    }
    Ok(())
}

fn content<'a>(
    name: &str,
    path: &Path,
    rendered: &'a Rendered,
    files: &[std::path::PathBuf],
) -> Result<Cow<'a, str>> {
    let base = &rendered[name];
    if name == "knip" {
        let directory = path.parent().unwrap_or_else(|| Path::new(""));
        let generated: Vec<std::path::PathBuf> = files
            .iter()
            .filter(|file| {
                crate::tools::TOOLS
                    .iter()
                    .filter_map(|tool| tool.config.as_ref())
                    .any(|config| file.file_name() == Path::new(config.path).file_name())
            })
            .cloned()
            .collect();
        return knip::scope(base, directory, files, &generated).map(Cow::Owned);
    }
    Ok(Cow::Borrowed(base))
}

/// A Git checkout on Windows can change the line endings of a file, also of the
/// embedded content. The generated files always have LF.
fn lf(text: &str) -> String {
    text.replace("\r\n", "\n")
}
