//! The exception file `repoctl.toml`: the settings that differ between projects.

mod parse;
mod validate;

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
        let path = Path::new(&self.path);
        if self.path.ends_with('/') {
            file.starts_with(path)
        } else {
            file == path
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
