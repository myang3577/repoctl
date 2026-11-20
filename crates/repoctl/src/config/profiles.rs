//! Library profiles of the oxlint config: entries that apply only when a project depends on
//! an npm package. The data is in `oxlint.profiles.json`, so a new profile needs no code.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::render_json::{parse, parses_to, setting};
use crate::error::{Fatal, Result};

const PROFILES: &str = include_str!("../tools/configs/oxlint.profiles.json");
const SECTIONS: &[&str] = &[
    "dependencies",
    "devDependencies",
    "peerDependencies",
    "optionalDependencies",
];
const WIDTH: usize = 100;

/// The package names in the dependency sections of each `package.json` in `files`. A file that
/// cannot be read or parsed has no names: the tools report such a file.
pub(crate) fn dependencies(root: &Path, files: &[PathBuf]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for file in files
        .iter()
        .filter(|file| file.file_name().is_some_and(|name| name == "package.json"))
    {
        let Ok(text) = std::fs::read_to_string(root.join(file)) else {
            continue;
        };
        let Ok(manifest) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        for section in SECTIONS {
            if let Some(section) = manifest.get(section).and_then(Value::as_object) {
                names.extend(section.keys().cloned());
            }
        }
    }
    names
}

/// Merges the profiles of the packages in `dependencies` into the embedded oxlint config.
/// The profiles apply in file order. For a rule, the severity is replaced, a list in the
/// options is appended to the list of the same name, and any other option is replaced. A rule
/// that the embedded config does not have goes at the start of `rules`. The `overrides` of a
/// profile go after the embedded ones, so they win for the files that they name. The comments
/// stay.
pub(super) fn apply(content: &str, dependencies: &BTreeSet<String>) -> Result<String> {
    let profiles = parse(PROFILES)
        .map_err(|error| Fatal::one(format!("the oxlint profiles are invalid: {error}")))?;
    let selected: Vec<&Value> = profiles
        .as_array()
        .into_iter()
        .flatten()
        .filter(|profile| {
            profile
                .get("package")
                .and_then(Value::as_str)
                .is_some_and(|package| dependencies.contains(package))
        })
        .collect();
    if selected.is_empty() {
        return Ok(content.to_owned());
    }
    let mut expected = parse(content).map_err(|error| {
        Fatal::one(format!("the embedded config of oxlint is invalid: {error}"))
    })?;
    let touched = merge(&mut expected, &selected).map_err(invalid)?;
    let overrides = add_overrides(&mut expected, &selected).map_err(invalid)?;
    let text = edit(content, &expected, &touched).map_err(invalid)?;
    let text = insert_overrides(&text, &overrides).map_err(invalid)?;
    if parses_to(&text, &expected) {
        Ok(text)
    } else {
        Err(invalid("the result is not the expected JSON".to_owned()))
    }
}

fn invalid(reason: impl std::fmt::Display) -> Fatal {
    Fatal::one(format!("the oxlint profiles do not fit: {reason}"))
}

/// Merges the rules of the profiles into `expected`. Returns the keys of the changed rules,
/// in order of the first change.
fn merge<'a>(
    expected: &mut Value,
    profiles: &[&'a Value],
) -> std::result::Result<Vec<&'a str>, String> {
    let rules = expected
        .get_mut("rules")
        .and_then(Value::as_object_mut)
        .ok_or("the config has no object `rules`")?;
    let mut touched: Vec<&str> = Vec::new();
    for profile in profiles {
        let entries = profile
            .get("rules")
            .and_then(Value::as_object)
            .ok_or("a profile has no object `rules`")?;
        for (key, value) in entries {
            let merged = match rules.get(key) {
                Some(base) => combine(key, base, value)?,
                None => value.clone(),
            };
            rules.insert(key.clone(), merged);
            if !touched.contains(&key.as_str()) {
                touched.push(key);
            }
        }
    }
    Ok(touched)
}

/// Appends the `overrides` entries of the profiles to the `overrides` of `expected`. Returns
/// the new entries.
fn add_overrides(
    expected: &mut Value,
    profiles: &[&Value],
) -> std::result::Result<Vec<Value>, String> {
    let added: Vec<Value> = profiles
        .iter()
        .filter_map(|profile| profile.get("overrides").and_then(Value::as_array))
        .flatten()
        .cloned()
        .collect();
    if added.is_empty() {
        return Ok(added);
    }
    expected
        .get_mut("overrides")
        .and_then(Value::as_array_mut)
        .ok_or("the config has no array `overrides`")?
        .extend(added.iter().cloned());
    Ok(added)
}

/// Writes the new `overrides` entries before the closing `]` of the array. The array must
/// have its closing `]` on a line of its own, with the indent of the `"overrides": [` line.
fn insert_overrides(text: &str, entries: &[Value]) -> std::result::Result<String, String> {
    if entries.is_empty() {
        return Ok(text.to_owned());
    }
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let start = lines
        .iter()
        .position(|line| line.trim() == "\"overrides\": [")
        .ok_or("the text has no line for `overrides`")?;
    let indent = indent_of(&lines[start]);
    let end = (start + 1..lines.len())
        .find(|&at| lines[at].trim() == "]" && indent_of(&lines[at]) == indent)
        .ok_or("the text has no closing line for `overrides`")?;
    let last = (start + 1..end)
        .rev()
        .find(|&at| !lines[at].trim_start().starts_with("//"))
        .ok_or("`overrides` has no entry")?;
    lines[last].push(',');
    let pad = " ".repeat(indent + 2);
    let mut new_lines: Vec<String> = Vec::new();
    for entry in entries {
        let pretty = serde_json::to_string_pretty(entry).map_err(|error| error.to_string())?;
        new_lines.extend(pretty.lines().map(|line| format!("{pad}{line}")));
        if let Some(last_line) = new_lines.last_mut() {
            last_line.push(',');
        }
    }
    if let Some(last_line) = new_lines.last_mut() {
        last_line.pop();
    }
    lines.splice(end..end, new_lines);
    Ok(lines.join("\n") + "\n")
}

/// Writes the merged rules into the text. A changed rule replaces its lines. A new rule goes
/// at the start of `rules`.
fn edit(content: &str, expected: &Value, touched: &[&str]) -> std::result::Result<String, String> {
    let mut lines: Vec<String> = content.lines().map(str::to_owned).collect();
    let rules_at = lines
        .iter()
        .position(|line| line.trim() == "\"rules\": {")
        .ok_or("the text has no line for `rules`")?;
    let indent = indent_of(&lines[rules_at]) + 2;
    let mut added = 0;
    for key in touched {
        let prefix = format!("\"{key}\":");
        let existing = lines
            .iter()
            .position(|line| indent_of(line) == indent && line.trim_start().starts_with(&prefix));
        let mut new_lines = entry_lines(key, &expected["rules"][*key], indent)?;
        let Some(start) = existing else {
            lines.splice(rules_at + 1 + added..rules_at + 1 + added, new_lines);
            added += 1;
            continue;
        };
        let end = entry_end(&lines, start, indent);
        // The last entry of an object has no comma.
        if !lines[end - 1].ends_with(',')
            && let Some(last) = new_lines.last_mut()
        {
            last.pop();
        }
        lines.splice(start..end, new_lines);
    }
    Ok(lines.join("\n") + "\n")
}

/// The entry ends before the next key or comment at its indent. A closing bracket at the same
/// indent belongs to the entry.
fn entry_end(lines: &[String], start: usize, indent: usize) -> usize {
    (start + 1..lines.len())
        .find(|&at| {
            let line = lines[at].trim_start();
            let closing = line.starts_with([']', '}']);
            !line.is_empty()
                && (indent_of(&lines[at]) < indent || (indent_of(&lines[at]) == indent && !closing))
        })
        .unwrap_or(lines.len())
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The lines of one rule entry, with a comma at the end. The value is on one line when it fits.
fn entry_lines(
    key: &str,
    value: &Value,
    indent: usize,
) -> std::result::Result<Vec<String>, String> {
    let name = serde_json::to_string(key).map_err(|error| error.to_string())?;
    let pad = " ".repeat(indent);
    let compact = format!("{pad}{name}: {value},");
    if compact.len() <= WIDTH {
        return Ok(vec![compact]);
    }
    let pretty = serde_json::to_string_pretty(value).map_err(|error| error.to_string())?;
    let mut lines: Vec<String> = pretty
        .lines()
        .enumerate()
        .map(|(index, line)| {
            if index == 0 {
                format!("{pad}{name}: {line}")
            } else {
                format!("{pad}{line}")
            }
        })
        .collect();
    if let Some(last) = lines.last_mut() {
        last.push(',');
    }
    Ok(lines)
}

/// The setting of a rule after a profile: the severity of the profile, and the options of
/// the embedded config with those of the profile merged in.
fn combine(key: &str, base: &Value, profile: &Value) -> std::result::Result<Value, String> {
    let (base, profile) = (setting(key, base)?, setting(key, profile)?);
    let mut merged = vec![profile[0].clone()];
    match (base.get(1), profile.get(1)) {
        (Some(Value::Object(base)), Some(Value::Object(own))) => {
            let mut options = base.clone();
            for (name, value) in own {
                match (options.get_mut(name), value) {
                    (Some(Value::Array(list)), Value::Array(more)) => {
                        list.extend(more.iter().cloned());
                    }
                    _ => {
                        options.insert(name.clone(), value.clone());
                    }
                }
            }
            merged.push(Value::Object(options));
        }
        (base, own) => merged.extend(own.or(base).cloned()),
    }
    Ok(Value::Array(merged))
}
