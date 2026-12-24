//! The exception file `repoctl.toml`: the settings that differ between projects. Each entry
//! needs a `reason`. The file cannot turn a rule off for the whole project.
//!
//! - `[[skip]]` removes a path from one tool. `[[allow]]` turns one rule off for a path
//!   (oxlint) or for one package of a project (deptry).
//! - `[[rules]]` adds a setting to the generated config of one tool. Each tool allows only
//!   the keys in its `rule_keys`; an oxlint entry with `files` becomes an override.
//! - `[[words]]` adds a word for typos, and `[[licenses]]` a license for cargo-deny.

mod gitleaks;
mod parse;
mod validate;

#[cfg(test)]
mod exception_list_tests;
#[cfg(test)]
mod gitleaks_tests;
#[cfg(test)]
mod package_tests;
#[cfg(test)]
mod tests;

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::error::{Fatal, Result};

/// The name of the exception file, in the repository root.
pub(crate) const FILE: &str = "repoctl.toml";

/// A path that one tool does not get.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Skip {
    pub(crate) tool: String,
    /// Relative to the root. A trailing `/` means a directory.
    pub(crate) path: String,
}

impl Skip {
    fn covers(&self, file: &Path) -> bool {
        covers(&self.path, file)
    }
}

/// Whether `path` names `file`: a directory when it ends with `/`, a file otherwise.
fn covers(path: &str, file: &Path) -> bool {
    let named = Path::new(path);
    if path.ends_with('/') {
        file.starts_with(named)
    } else {
        file == named
    }
}

/// One rule that is off for a path. The tool must support it (`Tool::allow`).
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Allow {
    pub(crate) tool: String,
    pub(crate) rule: String,
    /// Relative to the root. A trailing `/` means a directory. For a tool with `package`,
    /// the `pyproject.toml` of the project.
    pub(crate) path: String,
    /// The one package that the rule ignores, for a tool whose rules name packages.
    pub(crate) package: Option<String>,
}

impl Allow {
    fn covers(&self, file: &Path) -> bool {
        covers(&self.path, file)
    }

    /// The glob of the path for a generated config: `dir/**` for a directory.
    pub(crate) fn glob(&self) -> String {
        if self.path.ends_with('/') {
            format!("{}**", self.path)
        } else {
            self.path.clone()
        }
    }
}

/// A stricter setting for the generated config of one tool.
#[derive(Debug, PartialEq)]
pub(crate) struct Rule {
    pub(crate) tool: String,
    /// The dotted key path in the config.
    pub(crate) key: String,
    pub(crate) value: toml::Value,
    /// Globs relative to the root. The rule then applies to the matching files only, as an
    /// override of the generated config. `None` means all files.
    pub(crate) files: Option<Vec<String>>,
}

/// The entries of the exception file, in file order.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Exceptions {
    pub(crate) skips: Vec<Skip>,
    pub(crate) rules: Vec<Rule>,
    pub(crate) allows: Vec<Allow>,
    /// Words that typos accepts.
    pub(crate) words: Vec<String>,
    /// SPDX ids of licenses that cargo-deny accepts.
    pub(crate) licenses: Vec<String>,
}

impl Exceptions {
    /// Returns true when `tool` does not get `file`.
    pub(crate) fn skipped(&self, tool: &str, file: &Path) -> bool {
        self.skips
            .iter()
            .any(|skip| skip.tool == tool && skip.covers(file))
    }

    /// The rules of the named tools, in file order.
    pub(crate) fn rules_of<'a>(&'a self, tools: &'a [&str]) -> impl Iterator<Item = &'a Rule> {
        self.rules
            .iter()
            .filter(move |rule| tools.contains(&rule.tool.as_str()))
    }

    /// The `allow` entries of the named tools, in file order.
    pub(crate) fn allows_of<'a>(&'a self, tools: &'a [&str]) -> impl Iterator<Item = &'a Allow> {
        self.allows
            .iter()
            .filter(move |allow| tools.contains(&allow.tool.as_str()))
    }

    /// The deptry arguments for the project in `directory`: the packages of the `allow`
    /// entries of its `pyproject.toml`, as one mapping such as `DEP002=a|b,DEP001=c`. Empty
    /// with no entry.
    pub(crate) fn package_arguments(&self, tool: &str, directory: &Path) -> Vec<String> {
        let manifest = directory.join("pyproject.toml");
        let mut rules: Vec<(&str, Vec<&str>)> = Vec::new();
        for allow in self.allows.iter().filter(|allow| allow.tool == tool) {
            let (Some(package), true) = (&allow.package, Path::new(&allow.path) == manifest) else {
                continue;
            };
            match rules.iter_mut().find(|(rule, _)| *rule == allow.rule) {
                Some((_, packages)) => packages.push(package),
                None => rules.push((&allow.rule, vec![package])),
            }
        }
        if rules.is_empty() {
            return Vec::new();
        }
        let mapping: Vec<String> = rules
            .iter()
            .map(|(rule, packages)| format!("{rule}={}", packages.join("|")))
            .collect();
        vec!["--per-rule-ignores".to_owned(), mapping.join(",")]
    }
}

/// Reads the exception file of the repository. No file means no exceptions.
pub(crate) fn load(root: &Path) -> Result<Exceptions> {
    let path: PathBuf = root.join(FILE);
    match fs::read_to_string(&path) {
        Ok(text) => parse::parse(&text),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Exceptions::default()),
        Err(error) => Err(Fatal::one(format!("cannot read {FILE}: {error}"))),
    }
}

pub(crate) use validate::validate;
