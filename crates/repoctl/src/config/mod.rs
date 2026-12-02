//! Generated config files: the drift check, the write, the check for other config files,
//! and the removal of generated files that no selected tool uses.

pub(crate) mod knip;
mod merge;
mod others;
mod profiles;
mod render;
mod render_json;
pub(crate) mod stale;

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
use std::io::ErrorKind;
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

/// Builds the generated content of each tool in `tools` that has a config and is included
/// in `selected` (or all tools if `selected` is `None`), with LF line endings.
pub(crate) fn render_selected(
    tools: &[Tool],
    selected: Option<&HashSet<&'static str>>,
    exceptions: &Exceptions,
    dependencies: &BTreeSet<String>,
    python: &[Project],
) -> Result<Rendered> {
    let mut rendered = Rendered::new();
    let mut by_path: HashMap<&'static str, String> = HashMap::new();
    for tool in tools {
        if selected.is_some_and(|names| !names.contains(tool.name)) {
            continue;
        }
        let Some(config) = &tool.config else { continue };
        if let Some(existing) = by_path.get(config.path) {
            rendered.insert(tool.name, existing.clone());
            continue;
        }
        let sharing: Vec<&str> = tools
            .iter()
            .filter(|other| other.config.as_ref().is_some_and(|c| c.path == config.path))
            .map(|other| other.name)
            .collect();
        let text = lf(&render::render(
            tool,
            config,
            &sharing,
            exceptions,
            dependencies,
            python,
        )?);
        by_path.insert(config.path, text.clone());
        rendered.insert(tool.name, text);
    }
    Ok(rendered)
}

#[cfg(test)]
pub(crate) fn render_all(
    tools: &[Tool],
    exceptions: &Exceptions,
    dependencies: &BTreeSet<String>,
    python: &[Project],
) -> Result<Rendered> {
    render_selected(tools, None, exceptions, dependencies, python)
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
                Err(error) if error.kind() == ErrorKind::NotFound => problems.push(format!(
                    "{shown} is missing. It is the generated file of {name}. Run `repoctl fix`."
                )),
                Err(error) => problems.push(format!("cannot read {shown}: {error}")),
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
        let config_names: HashSet<&std::ffi::OsStr> = crate::tools::TOOLS
            .iter()
            .filter_map(|tool| tool.config.as_ref())
            .filter_map(|config| Path::new(config.path).file_name())
            .collect();
        let generated: HashSet<&Path> = files
            .iter()
            .map(std::path::PathBuf::as_path)
            .filter(|file| {
                file.file_name()
                    .is_some_and(|name| config_names.contains(name))
            })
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
