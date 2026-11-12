use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::select::Selection;

/// Returns one problem for each file in `files` that a selected tool reads as a config
/// file, except the generated file of the same tool. Such a file can weaken the
/// settings of repoctl. Tools that share a generated file share their other config files,
/// so only the first of them reports.
pub(crate) fn check_others(
    root: &Path,
    selections: &[Selection<'_>],
    files: &[PathBuf],
) -> Vec<String> {
    let mut problems = Vec::new();
    let mut reported = HashSet::new();
    for selection in selections {
        let tool = selection.tool;
        let generated = selection.config_files();
        let mut new = false;
        for path in &generated {
            new |= reported.insert(path.clone());
        }
        if !new && !generated.is_empty() {
            continue;
        }
        for entry in tool.others {
            let (name, table) = match entry.split_once(':') {
                Some((name, table)) => (name, Some(table)),
                None => (*entry, None),
            };
            for file in files {
                if file.file_name().is_some_and(|found| found == name) && !generated.contains(file)
                {
                    problems.extend(check_file(root, file, tool.name, table));
                }
            }
        }
    }
    problems
}

fn check_file(root: &Path, file: &Path, tool: &str, table: Option<&str>) -> Option<String> {
    let shown = file.display();
    let Some(table) = table else {
        return Some(format!(
            "{shown} is a config file of {tool}. Remove it. The settings of repoctl are in the \
             generated file."
        ));
    };
    let text = match fs::read_to_string(root.join(file)) {
        Ok(text) => text,
        Err(error) => return Some(format!("cannot read {shown}: {error}")),
    };
    let json = file
        .extension()
        .is_some_and(|extension| extension == "json");
    let found = if json {
        serde_json::from_str::<serde_json::Value>(&text)
            .ok()
            .map(|parsed| has_key(&parsed, table))
    } else {
        text.parse::<toml::Table>()
            .ok()
            .map(|parsed| has_table(&parsed, table))
    };
    let Some(found) = found else {
        return Some(format!(
            "{shown} is not valid {}, so repoctl cannot check it for settings of {tool}.",
            if json { "JSON" } else { "TOML" }
        ));
    };
    found.then(|| {
        format!(
            "{shown} has the table `{table}`, which is a config of {tool}. Remove it. The \
             settings of repoctl are in the generated file."
        )
    })
}

fn has_key(root: &serde_json::Value, path: &str) -> bool {
    let mut value = root;
    for key in path.split('.') {
        match value.get(key) {
            Some(inner) => value = inner,
            None => return false,
        }
    }
    true
}

fn has_table(root: &toml::Table, path: &str) -> bool {
    let mut table = root;
    for key in path.split('.') {
        match table.get(key) {
            Some(toml::Value::Table(inner)) => table = inner,
            _ => return false,
        }
    }
    true
}
