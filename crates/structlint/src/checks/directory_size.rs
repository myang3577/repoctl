use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::diagnostic::{Diagnostic, Rule};
use crate::limits::Limits;

type Entries<'a> = BTreeMap<&'a Path, BTreeSet<&'a OsStr>>;

/// Counts the entries of each directory under `roots`. An entry is a source file
/// or a subdirectory that contains source files. Other files are not counted.
#[cfg(feature = "walk")]
pub(crate) fn check(
    roots: &[PathBuf],
    files: &[&Path],
    limits: &Limits,
    out: &mut Vec<Diagnostic>,
) {
    report(&entries(roots, files), |_| true, limits, out);
}

/// Counts the entries of each directory in `files`, which are paths relative to one
/// root. Reports only the directories that contain a path of `changed`, at any depth.
pub(crate) fn check_changed(
    changed: &[&Path],
    files: &[&Path],
    limits: &Limits,
    out: &mut Vec<Diagnostic>,
) {
    let touched: BTreeSet<&Path> = changed
        .iter()
        .flat_map(|path| path.ancestors().skip(1))
        .collect();
    let first = out.len();
    report(
        &entries(&[PathBuf::new()], files),
        |directory| touched.contains(directory),
        limits,
        out,
    );
    for diagnostic in &mut out[first..] {
        if diagnostic.path.as_os_str().is_empty() {
            diagnostic.path = PathBuf::from(".");
        }
    }
}

fn entries<'a>(roots: &[PathBuf], files: &[&'a Path]) -> Entries<'a> {
    let mut entries: Entries<'a> = BTreeMap::new();
    for file in files {
        let Some(root) = roots.iter().find(|root| file.starts_with(root)) else {
            continue;
        };
        let mut child: &'a Path = file;
        while child != root.as_path() {
            let (Some(parent), Some(name)) = (child.parent(), child.file_name()) else {
                break;
            };
            entries.entry(parent).or_default().insert(name);
            child = parent;
        }
    }
    entries
}

fn report(
    entries: &Entries<'_>,
    wanted: impl Fn(&Path) -> bool,
    limits: &Limits,
    out: &mut Vec<Diagnostic>,
) {
    for (directory, names) in entries {
        if names.len() > limits.directory_entries && wanted(directory) {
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
