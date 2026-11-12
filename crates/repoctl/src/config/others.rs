use std::fs;
use std::path::{Path, PathBuf};

use crate::select::Selection;

/// Returns one problem for each file in `files` that a selected tool reads as a config
/// file, except the generated file of the same tool. Such a file can weaken the
/// settings of repoctl.
pub(crate) fn check_others(
    root: &Path,
    selections: &[Selection<'_>],
    files: &[PathBuf],
) -> Vec<String> {
    let mut problems = Vec::new();
    for selection in selections {
        let tool = selection.tool;
        let generated = tool.config.as_ref().map(|config| Path::new(config.path));
        for entry in tool.others {
            let (name, table) = match entry.split_once(':') {
                Some((name, table)) => (name, Some(table)),
                None => (*entry, None),
            };
            for file in files {
                if file.file_name().is_some_and(|found| found == name)
                    && Some(file.as_path()) != generated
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
    let Ok(parsed) = text.parse::<toml::Table>() else {
        return Some(format!(
            "{shown} is not valid TOML, so repoctl cannot check it for settings of {tool}."
        ));
    };
    has_table(&parsed, table).then(|| {
        format!(
            "{shown} has the table `{table}`, which is a config of {tool}. Remove it. The \
             settings of repoctl are in the generated file."
        )
    })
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
