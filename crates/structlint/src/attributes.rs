//! Files that `.gitattributes` marks as generated or vendored. The checks skip them.

use std::cmp::Reverse;
use std::path::{Path, PathBuf};

use ignore::Match;
use ignore::gitignore::{Gitignore, GitignoreBuilder};

use crate::error::Error;

const FILE_NAME: &str = ".gitattributes";

/// The attributes that GitHub Linguist defines for code that people do not write.
const ATTRIBUTES: [&str; 2] = ["linguist-generated", "linguist-vendored"];

/// The patterns of each `.gitattributes` file that applies to a check run.
pub(crate) struct Attributes {
    /// One matcher per file. The matcher of the deepest directory is first.
    matchers: Vec<Gitignore>,
}

impl Attributes {
    /// Reads the `.gitattributes` file of each of `directories` that has one.
    pub(crate) fn read(directories: &[PathBuf]) -> Result<Self, Error> {
        let mut matchers = Vec::new();
        for directory in directories {
            let path = directory.join(FILE_NAME);
            if path.is_file() {
                let text = std::fs::read_to_string(&path)
                    .map_err(|source| Error::Read { path, source })?;
                matchers.push(matcher(directory, &text)?);
            }
        }
        matchers.sort_by_key(|matcher| Reverse(matcher.path().components().count()));
        Ok(Self { matchers })
    }

    /// Returns whether `file`, an absolute path, is generated or vendored. The
    /// deepest `.gitattributes` file with a pattern for the file decides.
    pub(crate) fn skips(&self, file: &Path) -> bool {
        self.matchers
            .iter()
            .filter(|matcher| file.starts_with(matcher.path()))
            .find_map(|matcher| match matcher.matched(file, false) {
                Match::None => None,
                Match::Ignore(_) => Some(true),
                Match::Whitelist(_) => Some(false),
            })
            .unwrap_or(false)
    }
}

/// Builds a matcher from the lines that set or unset one of `ATTRIBUTES`.
fn matcher(directory: &Path, text: &str) -> Result<Gitignore, Error> {
    let mut builder = GitignoreBuilder::new(directory);
    for line in text.lines() {
        let mut words = line.split_whitespace();
        let Some(pattern) = words.next() else {
            continue;
        };
        // Comments, negative patterns (which Git rejects), and macro definitions.
        if pattern.starts_with(['#', '!', '[']) {
            continue;
        }
        let Some(set) = words.filter_map(marks).next_back() else {
            continue;
        };
        let rule = if set {
            pattern.to_owned()
        } else {
            format!("!{pattern}")
        };
        builder.add_line(None, &rule).map_err(Error::Walk)?;
    }
    builder.build().map_err(Error::Walk)
}

/// Returns whether `word` sets or unsets one of `ATTRIBUTES`. Other words give `None`.
fn marks(word: &str) -> Option<bool> {
    let (name, set) = match word.strip_prefix(['-', '!']) {
        Some(name) => (name, false),
        None => match word.split_once('=') {
            Some((name, value)) => (name, value == "true"),
            None => (word, true),
        },
    };
    ATTRIBUTES.contains(&name).then_some(set)
}
