//! The `[[rules]]` key `allowlists` of gitleaks. Each entry allows exact secrets in named
//! files only, so that one false positive does not hide other secrets of the same file.

use std::path::{Path, PathBuf};

use super::Rule;

/// The keys of one entry. `rules` is optional.
const KEYS: &[&str] = &["paths", "secrets", "rules", "reason"];

/// The first problem of an `allowlists` value, if any. `listed` also has the generated and
/// vendored files, because gitleaks scans them.
pub(super) fn allowlists_problem(rule: &Rule, listed: &[PathBuf], shown: &str) -> Option<String> {
    let entries = rule.value.as_array().filter(|entries| !entries.is_empty());
    let Some(entries) = entries else {
        return Some(format!(
            "{shown}: value must be a non-empty array of tables with `paths`, `secrets`, and \
             `reason`, and optional `rules`"
        ));
    };
    entries.iter().enumerate().find_map(|(index, entry)| {
        entry_problem(entry, listed)
            .map(|problem| format!("{shown}: entry {}: {problem}", index + 1))
    })
}

fn entry_problem(entry: &toml::Value, listed: &[PathBuf]) -> Option<String> {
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
    if let Some(problem) = paths.iter().find_map(|path| path_problem(path, listed)) {
        return Some(problem);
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

/// Why `path` is not one of the `listed` files, if it is not.
fn path_problem(path: &str, listed: &[PathBuf]) -> Option<String> {
    let exact = Path::new(path);
    if listed.iter().any(|file| file == exact) {
        return None;
    }
    let what = if path.contains(['*', '?', '[', ']', '{', '}']) {
        "is a glob. Give each file path exactly"
    } else if listed.iter().any(|file| file.starts_with(exact)) {
        "is a directory. Give each file path exactly"
    } else {
        "is not a regular tracked file or an untracked file that Git does not ignore. Give the \
         path from the repository root"
    };
    Some(format!("`{path}` {what}"))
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
