use std::borrow::Cow;
use std::collections::BTreeSet;

use toml::{Table, Value};

use super::merge::merge;
use crate::error::{Fatal, Result};
use crate::exceptions::{Allow, Exceptions, FILE, Rule};
use crate::python::{self, Project, Settings};
use crate::tools::{Config, Extension, Tool};

const PYTHON_COMMENT: &str = "# From each pyproject.toml: its directory, its `src` directory, \
                              and the lowest Python of\n# `requires-python`. ruff reads them \
                              only from a pyproject.toml next to this file.\n";

/// Returns the content of the generated file of `tool`: the embedded content, the
/// entries of the extension kind of the tool, the merged rules, and for ruff the settings of
/// the `python` projects. The comments of the embedded content stay. New top-level keys go
/// before the first table. Keys of existing tables go below their header; new tables go at
/// the end. `sharing` names the tools whose rules use this file.
pub(super) fn render(
    tool: &Tool,
    config: &Config,
    sharing: &[&str],
    exceptions: &Exceptions,
    dependencies: &BTreeSet<String>,
    python: &[Project],
) -> Result<String> {
    let rules: Vec<&Rule> = exceptions.rules_of(sharing).collect();
    let allows: Vec<&Allow> = exceptions.allows_of(sharing).collect();
    if tool.name == "knip" {
        return super::knip::render(&rules);
    }
    let project = if matches!(tool.name, "ruff" | "ruff-format") {
        python::settings(python)?
    } else {
        Settings::default()
    };
    let extended = match tool.extension {
        Some(Extension::Words) => !exceptions.words.is_empty(),
        Some(Extension::Licenses) => !exceptions.licenses.is_empty(),
        None => false,
    };
    let base_content = super::lf(config.content);
    let content = if tool.name == "oxlint" {
        Cow::Owned(super::profiles::apply(&base_content, dependencies)?)
    } else {
        Cow::Borrowed(base_content.as_str())
    };
    if rules.is_empty() && allows.is_empty() && !extended && project.is_empty() {
        return Ok(content.into_owned());
    }
    if tool.name == "gitleaks" {
        return Ok(super::gitleaks::render(&content, &rules));
    }
    let name = tool.name;
    if config.is_json() {
        return super::render_json::render(name, &content, &rules, &allows);
    }
    let mut expected: Table = base_content.parse().map_err(|error| {
        Fatal::one(format!("the embedded config of {name} is invalid: {error}"))
    })?;
    let mut text = base_content;
    match tool.extension {
        Some(Extension::Words) => add_words(&mut text, &mut expected, &exceptions.words)?,
        Some(Extension::Licenses) => {
            add_licenses(&mut text, &mut expected, &exceptions.licenses, name)?;
        }
        None => {}
    }
    add_rules(&mut text, &mut expected, &rules, name)?;
    add_python(&mut text, &mut expected, &project);
    // The text must be valid TOML and hold the embedded content and the new keys only.
    match text.parse::<Table>() {
        Ok(parsed) if parsed == expected => Ok(text),
        _ => Err(Fatal::one(format!(
            "{FILE}: the entries for {name} do not fit in the generated config of repoctl"
        ))),
    }
}

/// Each word is an accepted word and an accepted identifier. The lines go below the
/// header of each table, or in a new table when the embedded config has none, because a
/// TOML table can have one header.
fn add_words(text: &mut String, expected: &mut Table, words: &[String]) -> Result<()> {
    for list in ["extend-words", "extend-identifiers"] {
        let header = format!("[default.{list}]");
        let mut lines = String::new();
        for word in words {
            let mut pair = Table::new();
            pair.insert(word.clone(), Value::String(word.clone()));
            lines.push_str(&pair.to_string());
        }
        match text.find(&format!("{header}\n")) {
            Some(at) => text.insert_str(at + header.len() + 1, &lines),
            None => text.extend(["\n", &header, "\n", &lines]),
        }
        let default = expected
            .entry("default")
            .or_insert_with(|| Value::Table(Table::new()));
        let table = default
            .as_table_mut()
            .map(|default| {
                default
                    .entry(list)
                    .or_insert_with(|| Value::Table(Table::new()))
            })
            .and_then(Value::as_table_mut)
            .ok_or_else(|| Fatal::one("the embedded typos config has a wrong `default` table"))?;
        for word in words {
            table.insert(word.clone(), Value::String(word.clone()));
        }
    }
    Ok(())
}

/// Each license is added to the `licenses.allow` list. The embedded `allow` line is
/// replaced, because a TOML key can be set one time.
fn add_licenses(
    text: &mut String,
    expected: &mut Table,
    licenses: &[String],
    tool: &str,
) -> Result<()> {
    let Some(Value::Array(allowed)) = expected
        .get_mut("licenses")
        .and_then(Value::as_table_mut)
        .and_then(|table| table.get_mut("allow"))
    else {
        return Err(Fatal::one(format!(
            "the embedded config of {tool} has no `licenses.allow` list"
        )));
    };
    for license in licenses {
        if allowed.iter().any(|known| known.as_str() == Some(license)) {
            return Err(Fatal::one(format!(
                "{FILE}: [[licenses]] {license}: the generated config of repoctl already allows \
                 this license. Remove the entry."
            )));
        }
        allowed.push(Value::String(license.clone()));
    }
    let line = format!("allow = {}", Value::Array(allowed.clone()));
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let mut at = lines
        .iter()
        .enumerate()
        .filter(|(_, found)| found.starts_with("allow = ["));
    let (Some((index, _)), None) = (at.next(), at.next()) else {
        return Err(Fatal::one(format!(
            "the embedded config of {tool} must have one line that starts with `allow = [`"
        )));
    };
    lines[index] = line;
    *text = lines.join("\n") + "\n";
    Ok(())
}

fn add_rules(text: &mut String, expected: &mut Table, rules: &[&Rule], tool: &str) -> Result<()> {
    let merged = merge(rules)?;
    let mut parents: Vec<&str> = Vec::new();
    let mut top_level = String::new();
    for (key, value) in &merged {
        if lookup(expected, key).is_some() {
            return Err(Fatal::one(format!(
                "{FILE}: [[rules]] {tool} {key}: the generated config of repoctl already has \
                 this key"
            )));
        }
        insert(expected, key, value.clone());
        match key.rsplit_once('.') {
            Some((parent, _)) if !parents.contains(&parent) => parents.push(parent),
            Some(_) => {}
            None => top_level.extend([key, " = ", &value.to_string(), "\n"]),
        }
    }
    if !top_level.is_empty() {
        let at = first_table(text);
        text.insert_str(at, &top_level);
    }
    for parent in parents {
        let mut lines = String::new();
        for (key, value) in &merged {
            if let Some((owner, last)) = key.rsplit_once('.')
                && owner == parent
            {
                lines.extend([last, " = ", &value.to_string(), "\n"]);
            }
        }
        add_table(text, parent, &lines);
    }
    Ok(())
}

/// The ruff settings of the Python projects. The keys go below the last top-level key, and
/// the versions of single projects go in a new table at the end.
fn add_python(text: &mut String, expected: &mut Table, settings: &Settings) {
    if settings.is_empty() {
        return;
    }
    let mut keys = Table::new();
    if !settings.src.is_empty() {
        let src = settings.src.iter().cloned().map(Value::String).collect();
        keys.insert("src".to_owned(), Value::Array(src));
    }
    if let Some(target) = &settings.target {
        keys.insert("target-version".to_owned(), Value::String(target.clone()));
    }
    let mut lines = PYTHON_COMMENT.to_owned();
    for (key, value) in &keys {
        lines.extend([key, " = ", &value.to_string(), "\n"]);
    }
    let head = text[..first_table(text)].trim_end_matches('\n').len();
    if head == text.len() && head > 0 {
        text.push('\n');
    }
    let at = if head == 0 { 0 } else { head + 1 };
    text.insert_str(at, &lines);
    expected.extend(keys);
    if settings.per_file.is_empty() {
        return;
    }
    let mut versions = Table::new();
    for (glob, version) in &settings.per_file {
        versions.insert(glob.clone(), Value::String(version.clone()));
    }
    text.extend(["\n[per-file-target-version]\n", &versions.to_string()]);
    expected.insert("per-file-target-version".to_owned(), Value::Table(versions));
}

fn add_table(text: &mut String, parent: &str, lines: &str) {
    let header = format!("[{parent}]\n");
    let at = if text.starts_with(&header) {
        Some(0)
    } else {
        text.find(&format!("\n{header}")).map(|at| at + 1)
    };
    match at {
        Some(at) => text.insert_str(at + header.len(), lines),
        None => text.extend(["\n", &header, lines]),
    }
}

/// The byte position of the first table header, or the end of the text. A key after
/// a table header would belong to that table.
fn first_table(text: &str) -> usize {
    let mut position = 0;
    for line in text.split_inclusive('\n') {
        if line.starts_with('[') {
            return position;
        }
        position += line.len();
    }
    position
}

fn lookup<'a>(table: &'a Table, key: &str) -> Option<&'a Value> {
    let mut parts = key.split('.');
    let mut value = table.get(parts.next()?)?;
    for part in parts {
        value = value.as_table()?.get(part)?;
    }
    Some(value)
}

fn insert(table: &mut Table, key: &str, value: Value) {
    match key.split_once('.') {
        None => {
            table.insert(key.to_owned(), value);
        }
        Some((head, rest)) => {
            let inner = table
                .entry(head)
                .or_insert_with(|| Value::Table(Table::new()));
            if let Value::Table(inner) = inner {
                insert(inner, rest, value);
            }
        }
    }
}
