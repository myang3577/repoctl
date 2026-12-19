//! The `[[rules]]` key `allowlists` of gitleaks. Each entry allows exact secrets in named
//! files only, so that one false positive does not hide other secrets of the same file.

use std::path::{Path, PathBuf};

use super::Rule;

/// The keys of one entry. `rules` is optional.
const KEYS: &[&str] = &["paths", "secrets", "rules", "reason"];

/// The first problem of an `allowlists` value, if any.
pub(super) fn allowlists_problem(rule: &Rule, files: &[PathBuf], shown: &str) -> Option<String> {
    let entries = rule.value.as_array().filter(|entries| !entries.is_empty());
    let Some(entries) = entries else {
        return Some(format!(
            "{shown}: value must be a non-empty array of tables with `paths`, `secrets`, and \
             `reason`, and optional `rules`"
        ));
    };
    entries.iter().enumerate().find_map(|(index, entry)| {
        entry_problem(entry, files)
            .map(|problem| format!("{shown}: entry {}: {problem}", index + 1))
    })
}

fn entry_problem(entry: &toml::Value, files: &[PathBuf]) -> Option<String> {
    let Some(table) = entry.as_table() else {
        return Some("must be a table".to_owned());
    };
    if let Some(key) = table.keys().find(|key| !KEYS.contains(&key.as_str())) {
        return Some(format!(
            "unknown key `{key}`. Allowed keys: {}",
            KEYS.join(", ")
        ));
    }
    let reason = table.get("reason").and_then(toml::Value::as_str);
    if reason.is_none_or(|reason| reason.trim().is_empty()) {
        return Some("missing or empty `reason`".to_owned());
    }
    let paths = match texts(table, "paths") {
        Ok(paths) => paths,
        Err(problem) => return Some(problem),
    };
    if let Some(path) = paths
        .iter()
        .find(|path| !files.iter().any(|file| file == Path::new(path)))
    {
        return Some(format!(
            "`{path}` must name a file of the repository, not a directory or a glob"
        ));
    }
    if let Err(problem) = texts(table, "secrets") {
        return Some(problem);
    }
    if table.contains_key("rules")
        && let Err(problem) = texts(table, "rules")
    {
        return Some(problem);
    }
    None
}

/// The strings of `key`: a non-empty array of non-empty strings.
fn texts<'a>(table: &'a toml::Table, key: &str) -> Result<Vec<&'a str>, String> {
    let problem = || format!("`{key}` must be a non-empty array of non-empty strings");
    let items = table
        .get(key)
        .and_then(toml::Value::as_array)
        .filter(|items| !items.is_empty())
        .ok_or_else(problem)?;
    items
        .iter()
        .map(|item| {
            item.as_str()
                .filter(|text| !text.trim().is_empty())
                .ok_or_else(problem)
        })
        .collect()
}
