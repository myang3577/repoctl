use super::{Allow, Exceptions, FILE, Rule, Skip};
use crate::error::{Fatal, Result};

type Entry = toml::Table;

/// The tables of the exception file.
pub(super) const KINDS: [&str; 5] = ["skip", "allow", "rules", "words", "licenses"];

/// Reads the text of the exception file. It does not use `serde` derive. It reports each
/// unknown key with the allowed keys, each missing key, each wrong type, and each blank reason.
pub(super) fn parse(text: &str) -> Result<Exceptions> {
    let table: toml::Table = text
        .parse()
        .map_err(|error| Fatal::one(format!("{FILE} is not valid TOML: {error}")))?;
    let mut problems = Vec::new();
    let mut exceptions = Exceptions::default();
    for (key, value) in &table {
        match key.as_str() {
            "skip" => exceptions.skips = collect(key, value, &mut problems, skip),
            "allow" => exceptions.allows = collect(key, value, &mut problems, allow),
            "rules" => exceptions.rules = collect(key, value, &mut problems, rule),
            "words" => {
                exceptions.words = collect(key, value, &mut problems, |label, entry, problems| {
                    named(label, entry, "word", problems)
                });
            }
            "licenses" => {
                exceptions.licenses =
                    collect(key, value, &mut problems, |label, entry, problems| {
                        named(label, entry, "license", problems)
                    });
            }
            other => problems.push(format!(
                "{FILE}: unknown key `{other}`. Allowed keys: {}",
                KINDS.join(", ")
            )),
        }
    }
    if problems.is_empty() {
        Ok(exceptions)
    } else {
        Err(Fatal(problems))
    }
}

/// Reads each entry of one kind with `read`.
fn collect<T>(
    kind: &str,
    value: &toml::Value,
    problems: &mut Vec<String>,
    read: impl Fn(&str, &Entry, &mut Vec<String>) -> Option<T>,
) -> Vec<T> {
    let found = entries(kind, value, problems);
    found
        .into_iter()
        .filter_map(|(label, entry)| read(&label, entry, problems))
        .collect()
}

/// The entries of one kind, each with its label for messages.
fn entries<'a>(
    kind: &str,
    value: &'a toml::Value,
    problems: &mut Vec<String>,
) -> Vec<(String, &'a Entry)> {
    let Some(array) = value.as_array() else {
        problems.push(format!("{FILE}: `{kind}` must be an array of tables"));
        return Vec::new();
    };
    let mut found = Vec::new();
    for (index, item) in array.iter().enumerate() {
        let label = format!("{FILE}: [[{kind}]] entry {}", index + 1);
        match item.as_table() {
            Some(entry) => found.push((label, entry)),
            None => problems.push(format!("{label}: must be a table")),
        }
    }
    found
}

fn skip(label: &str, entry: &Entry, problems: &mut Vec<String>) -> Option<Skip> {
    unknown_keys(label, entry, &["tool", "path", "reason"], problems);
    let tool = string(label, entry, "tool", problems);
    let path = string(label, entry, "path", problems)
        .and_then(|text| non_empty(label, "path", text, problems));
    reason(label, entry, problems);
    Some(Skip {
        tool: tool?,
        path: path?,
    })
}

fn allow(label: &str, entry: &Entry, problems: &mut Vec<String>) -> Option<Allow> {
    let keys = ["tool", "rule", "path", "package", "reason"];
    unknown_keys(label, entry, &keys, problems);
    let tool = string(label, entry, "tool", problems);
    let rule = string(label, entry, "rule", problems)
        .and_then(|text| non_empty(label, "rule", text, problems));
    let path = string(label, entry, "path", problems)
        .and_then(|text| non_empty(label, "path", text, problems));
    // The key is optional. With the key, a wrong value is a problem.
    let package = entry.contains_key("package").then(|| {
        string(label, entry, "package", problems)
            .and_then(|text| non_empty(label, "package", text, problems))
    });
    reason(label, entry, problems);
    Some(Allow {
        tool: tool?,
        rule: rule?,
        path: path?,
        package: match package {
            Some(found) => Some(found?),
            None => None,
        },
    })
}

/// An entry with one name key and a reason: a word or a license.
fn named(label: &str, entry: &Entry, key: &str, problems: &mut Vec<String>) -> Option<String> {
    unknown_keys(label, entry, &[key, "reason"], problems);
    let name = string(label, entry, key, problems);
    reason(label, entry, problems);
    non_empty(label, key, name?, problems)
}

fn rule(label: &str, entry: &Entry, problems: &mut Vec<String>) -> Option<Rule> {
    unknown_keys(
        label,
        entry,
        &["tool", "key", "value", "files", "reason"],
        problems,
    );
    let tool = string(label, entry, "tool", problems);
    let key = string(label, entry, "key", problems);
    let value = entry.get("value").cloned();
    if value.is_none() {
        problems.push(format!("{label}: missing key `value`"));
    }
    let files = entry
        .get("files")
        .and_then(|files| globs(label, files, problems));
    reason(label, entry, problems);
    Some(Rule {
        tool: tool?,
        key: non_empty(label, "key", key?, problems)?,
        value: value?,
        files: if entry.contains_key("files") {
            Some(files?)
        } else {
            None
        },
    })
}

/// The `files` array: at least one glob, and no glob is empty.
fn globs(label: &str, value: &toml::Value, problems: &mut Vec<String>) -> Option<Vec<String>> {
    let Some(array) = value.as_array() else {
        problems.push(format!("{label}: `files` must be an array of strings"));
        return None;
    };
    if array.is_empty() {
        problems.push(format!("{label}: `files` must not be empty"));
        return None;
    }
    let mut found = Vec::new();
    for item in array {
        match item.as_str() {
            Some(glob) if !glob.trim().is_empty() => found.push(glob.to_owned()),
            Some(_) => problems.push(format!("{label}: `files` must not have an empty glob")),
            None => problems.push(format!("{label}: `files` must be an array of strings")),
        }
    }
    (found.len() == array.len()).then_some(found)
}

fn unknown_keys(label: &str, entry: &Entry, allowed: &[&str], problems: &mut Vec<String>) {
    for key in entry.keys() {
        if !allowed.contains(&key.as_str()) {
            problems.push(format!(
                "{label}: unknown key `{key}`. Allowed keys: {}",
                allowed.join(", ")
            ));
        }
    }
}

fn string(label: &str, entry: &Entry, key: &str, problems: &mut Vec<String>) -> Option<String> {
    match entry.get(key) {
        Some(toml::Value::String(text)) => Some(text.clone()),
        Some(_) => {
            problems.push(format!("{label}: `{key}` must be a string"));
            None
        }
        None => {
            problems.push(format!("{label}: missing key `{key}`"));
            None
        }
    }
}

fn reason(label: &str, entry: &Entry, problems: &mut Vec<String>) {
    if let Some(text) = string(label, entry, "reason", problems) {
        non_empty(label, "reason", text, problems);
    }
}

fn non_empty(label: &str, key: &str, text: String, problems: &mut Vec<String>) -> Option<String> {
    if text.trim().is_empty() {
        problems.push(format!("{label}: `{key}` must not be empty"));
        None
    } else {
        Some(text)
    }
}
