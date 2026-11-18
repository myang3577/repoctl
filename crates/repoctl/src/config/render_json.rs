use std::collections::HashMap;

use serde_json::Value;

use crate::error::{Fatal, Result};
use crate::exceptions::{FILE, Rule};
use crate::tools::Config;

/// Adds the `rules` entries to the embedded JSON config of a tool. Each key is
/// `<object>.<name>`, and the object must be in the embedded text as a line `"<object>": {`.
/// The entries go as new lines after that line, so the comments stay. A key can be set one
/// time, because a value such as an oxlint rule setting is an array that must not be joined.
pub(super) fn render(tool: &str, config: &Config, rules: &[&Rule]) -> Result<String> {
    let invalid = |reason: String| {
        Fatal::one(format!(
            "{FILE}: the entries for {tool} do not fit in the generated config of repoctl: \
             {reason}"
        ))
    };
    let mut expected = parse(config.content).map_err(|error| {
        Fatal::one(format!("the embedded config of {tool} is invalid: {error}"))
    })?;
    let mut lines: Vec<String> = config.content.lines().map(str::to_owned).collect();
    let mut added: HashMap<&str, usize> = HashMap::new();
    let (scoped, global): (Vec<&Rule>, Vec<&Rule>) =
        rules.iter().partition(|rule| rule.files.is_some());
    for (index, rule) in global.iter().enumerate() {
        if global[..index].iter().any(|other| other.key == rule.key) {
            return Err(Fatal::one(format!(
                "{FILE}: [[rules]] {tool} {}: a key can be set one time, because its value is not \
                 merged",
                rule.key
            )));
        }
        let (object, name) = rule
            .key
            .split_once('.')
            .ok_or_else(|| invalid(format!("the key `{}` has no object", rule.key)))?;
        let entries = expected
            .get_mut(object)
            .and_then(Value::as_object_mut)
            .ok_or_else(|| invalid(format!("the config has no object `{object}`")))?;
        if entries.contains_key(name) {
            return Err(Fatal::one(format!(
                "{FILE}: [[rules]] {tool} {}: the generated config of repoctl already has this \
                 key",
                rule.key
            )));
        }
        let value = serde_json::to_value(&rule.value)
            .map_err(|error| invalid(format!("`{}`: {error}", rule.key)))?;
        let name_text = serde_json::to_string(name).map_err(|error| invalid(error.to_string()))?;
        let at = lines
            .iter()
            .position(|line| line.trim() == format!("\"{object}\": {{"))
            .ok_or_else(|| invalid(format!("the text has no line for `{object}`")))?;
        let indent = lines[at].len() - lines[at].trim_start().len();
        let count = added.entry(object).or_default();
        lines.insert(
            at + 1 + *count,
            format!("{}{name_text}: {value},", " ".repeat(indent + 2)),
        );
        *count += 1;
        entries.insert(name.to_owned(), value);
    }
    add_overrides(tool, &scoped, &mut lines, &mut expected)?;
    let text = lines.join("\n") + "\n";
    match parse(&text) {
        Ok(parsed) if parsed == expected => Ok(text),
        _ => Err(invalid("the result is not the expected JSON".to_owned())),
    }
}

/// Adds one entry to `overrides` for each rule that has `files`, after the entries of the
/// embedded config, because the last matching override wins. The `overrides` array must
/// have its closing `]` on a line of its own, with the indent of the `"overrides": [` line.
fn add_overrides(
    tool: &str,
    rules: &[&Rule],
    lines: &mut Vec<String>,
    expected: &mut Value,
) -> Result<()> {
    if rules.is_empty() {
        return Ok(());
    }
    let invalid = |reason: String| {
        Fatal::one(format!(
            "{FILE}: the entries for {tool} do not fit in the generated config of repoctl: \
             {reason}"
        ))
    };
    let start = lines
        .iter()
        .position(|line| line.trim() == "\"overrides\": [")
        .ok_or_else(|| invalid("the text has no line for `overrides`".to_owned()))?;
    let indent = lines[start].len() - lines[start].trim_start().len();
    let end = lines[start..]
        .iter()
        .position(|line| line.trim() == "]" && line.len() - line.trim_start().len() == indent)
        .map(|offset| start + offset)
        .ok_or_else(|| invalid("the text has no closing line for `overrides`".to_owned()))?;
    let last = (start + 1..end)
        .rev()
        .find(|&at| !lines[at].trim_start().starts_with("//"))
        .ok_or_else(|| invalid("`overrides` has no entry".to_owned()))?;
    lines[last].push(',');
    let overrides = expected
        .get_mut("overrides")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| invalid("the config has no array `overrides`".to_owned()))?;
    let mut new_lines = Vec::new();
    for (index, rule) in rules.iter().enumerate() {
        let same = rules[..index]
            .iter()
            .any(|other| other.key == rule.key && other.files == rule.files);
        if same {
            return Err(Fatal::one(format!(
                "{FILE}: [[rules]] {tool} {}: two entries have the same key and the same `files`, \
                 and the value is not merged",
                rule.key
            )));
        }
        let (object, name) = rule
            .key
            .split_once('.')
            .ok_or_else(|| invalid(format!("the key `{}` has no object", rule.key)))?;
        if object != "rules" {
            return Err(invalid(format!(
                "`files` works only for a key of the object `rules`, not `{}`",
                rule.key
            )));
        }
        let value = serde_json::to_value(&rule.value)
            .map_err(|error| invalid(format!("`{}`: {error}", rule.key)))?;
        let entry = serde_json::json!({ "files": rule.files, "rules": { name: value } });
        new_lines.push(format!("{}{entry},", " ".repeat(indent + 2)));
        overrides.push(entry);
    }
    if let Some(final_line) = new_lines.last_mut() {
        final_line.pop();
    }
    lines.splice(end..end, new_lines);
    Ok(())
}

/// Parses JSON that has comments only in whole lines.
pub(super) fn parse(text: &str) -> serde_json::Result<Value> {
    let plain: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    serde_json::from_str::<Value>(&plain.join("\n"))
}
