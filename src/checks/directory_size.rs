use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::diagnostic::{Diagnostic, Rule};
use crate::limits::Limits;

/// Counts the entries of each directory under `roots`. An entry is a source file
/// or a subdirectory that contains source files. Other files are not counted.
pub(crate) fn check(
    roots: &[PathBuf],
    files: &[&Path],
    limits: &Limits,
    out: &mut Vec<Diagnostic>,
) {
    let mut entries: BTreeMap<&Path, BTreeSet<&OsStr>> = BTreeMap::new();
    for file in files {
        let Some(root) = roots.iter().find(|root| file.starts_with(root)) else {
            continue;
        };
        let mut child: &Path = file;
        while child != root.as_path() {
            let (Some(parent), Some(name)) = (child.parent(), child.file_name()) else {
                break;
            };
            entries.entry(parent).or_default().insert(name);
            child = parent;
        }
    }
    for (directory, names) in entries {
        if names.len() > limits.directory_entries {
            out.push(Diagnostic {
                path: directory.to_path_buf(),
                line: None,
                rule: Rule::DirectorySize,
                message: format!(
                    "directory has {} entries (limit {})",
                    names.len(),
                    limits.directory_entries
                ),
            });
        }
    }
}
