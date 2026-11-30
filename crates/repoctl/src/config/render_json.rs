use std::collections::HashMap;

use serde_json::Value;

use crate::error::{Fatal, Result};
use crate::exceptions::{Allow, FILE, Rule};

/// Adds the `rules` entries to the embedded JSON config of a tool. Each key is
/// `<object>.<name>`, and the object must be in the embedded text as a line `"<object>": {`.
/// The entries go as new lines after that line, so the comments stay. A key can be set one
/// time, because a value such as an oxlint rule setting is an array that must not be joined.
pub(super) fn render(
    tool: &str,
    content: &str,
    rules: &[&Rule],
    allows: &[&Allow],
) -> Result<String> {
    let invalid = |reason: String| {
        Fatal::one(format!(
            "{FILE}: the entries for {tool} do not fit in the generated config of repoctl: \
             {reason}"
        ))
    };
    let mut expected = parse(content).map_err(|error| {
        Fatal::one(format!("the embedded config of {tool} is invalid: {error}"))
    })?;
    let mut lines: Vec<String> = content.lines().map(str::to_owned).collect();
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
    add_overrides(tool, &global, &scoped, allows, &mut lines, &mut expected)?;
    let text = lines.join("\n") + "\n";
    if parses_to(&text, &expected) {
        Ok(text)
    } else {
        Err(invalid("the result is not the expected JSON".to_owned()))
    }
}

/// Whether `text` is JSON, with whole-line comments, that equals `expected`.
pub(super) fn parses_to(text: &str, expected: &Value) -> bool {
    parse(text).is_ok_and(|parsed| parsed == *expected)
}

/// Finds the closing line and last entry line of `"overrides": [...]` in `lines`.
pub(super) fn overrides_bounds(
    lines: &[String],
) -> std::result::Result<(usize, usize, usize), &'static str> {
    let start = lines
        .iter()
        .position(|line| line.trim() == "\"overrides\": [")
        .ok_or("the text has no line for `overrides`")?;
    let indent = lines[start].len() - lines[start].trim_start().len();
    let end = (start + 1..lines.len())
        .find(|&at| {
            lines[at].trim() == "]" && lines[at].len() - lines[at].trim_start().len() == indent
        })
        .ok_or("the text has no closing line for `overrides`")?;
    let last = (start + 1..end)
        .rev()
        .find(|&at| {
            let trimmed = lines[at].trim();
            !trimmed.is_empty() && !trimmed.starts_with("//")
        })
        .ok_or("`overrides` has no entry")?;
    Ok((indent, last, end))
}

/// Adds one entry to `overrides` for each rule that has `files`, after the entries of the
/// embedded config, because the last matching override wins. The `allow` entries follow, one
/// override for each rule with the files in file order, so that they win over the rules. The
/// `overrides` array must have its closing `]` on a line of its own, with the indent of the
/// `"overrides": [` line.
fn add_overrides(
    tool: &str,
    global: &[&Rule],
    rules: &[&Rule],
    allows: &[&Allow],
    lines: &mut Vec<String>,
    expected: &mut Value,
) -> Result<()> {
    if rules.is_empty() && allows.is_empty() {
        return Ok(());
    }
    let invalid = |reason: String| {
        Fatal::one(format!(
            "{FILE}: the entries for {tool} do not fit in the generated config of repoctl: \
             {reason}"
        ))
    };
    let (indent, last, end) =
        overrides_bounds(lines).map_err(|reason| invalid(reason.to_owned()))?;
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
        let mut value = serde_json::to_value(&rule.value)
            .map_err(|error| invalid(format!("`{}`: {error}", rule.key)))?;
        // An override replaces the options of a rule, so it must hold the global ones too.
        if let Some(base) = global.iter().find(|other| other.key == rule.key) {
            let base = serde_json::to_value(&base.value)
                .map_err(|error| invalid(format!("`{}`: {error}", rule.key)))?;
            value = combine(name, &base, &value).map_err(invalid)?;
        }
        let entry = serde_json::json!({ "files": rule.files, "rules": { name: value } });
        new_lines.push(format!("{}{entry},", " ".repeat(indent + 2)));
        overrides.push(entry);
    }
    let mut turned_off: Vec<&str> = Vec::new();
    for allow in allows {
        if turned_off.contains(&allow.rule.as_str()) {
            continue;
        }
        turned_off.push(&allow.rule);
        let globs: Vec<String> = allows
            .iter()
            .filter(|other| other.rule == allow.rule)
            .map(|other| other.glob())
            .collect();
        let entry = serde_json::json!({ "files": globs, "rules": { allow.rule.as_str(): "off" } });
        new_lines.push(format!("{}{entry},", " ".repeat(indent + 2)));
        overrides.push(entry);
    }
    if let Some(final_line) = new_lines.last_mut() {
        final_line.pop();
    }
    lines.splice(end..end, new_lines);
    Ok(())
}

/// Gives the setting of a restriction rule for some files: the global setting and the
/// setting for the files together. The severity is the one of `scoped`.
///
/// - `eslint/no-restricted-imports`: the `paths` and `patterns` arrays are joined, global
///   first.
/// - `eslint/no-restricted-globals`: the lists are joined, global first.
/// - `typescript/no-restricted-types`: the `types` maps are joined. `scoped` wins for a type.
///
/// The other options of an object are the options of `scoped`.
fn combine(rule: &str, global: &Value, scoped: &Value) -> std::result::Result<Value, String> {
    let (global, scoped) = (setting(rule, global)?, setting(rule, scoped)?);
    let mut merged = vec![scoped[0].clone()];
    if rule == "eslint/no-restricted-globals" {
        merged.extend(global[1..].iter().chain(&scoped[1..]).cloned());
        return Ok(Value::Array(merged));
    }
    let (Some(global_options), Some(scoped_options)) = (global.get(1), scoped.get(1)) else {
        merged.extend(global.get(1).or(scoped.get(1)).cloned());
        return Ok(Value::Array(merged));
    };
    let (Some(global_options), Some(scoped_options)) =
        (global_options.as_object(), scoped_options.as_object())
    else {
        return Err(format!("the options of `{rule}` must be an object"));
    };
    let mut options = scoped_options.clone();
    for (name, base) in global_options {
        let Some(own) = scoped_options.get(name) else {
            options.insert(name.clone(), base.clone());
            continue;
        };
        match (base, own) {
            (Value::Array(base), Value::Array(own)) if name != "types" => {
                options.insert(name.clone(), base.iter().chain(own).cloned().collect());
            }
            (Value::Object(base), Value::Object(own)) if name == "types" => {
                let mut types = base.clone();
                types.extend(own.clone());
                options.insert(name.clone(), Value::Object(types));
            }
            _ => {}
        }
    }
    merged.push(Value::Object(options));
    Ok(Value::Array(merged))
}

/// The setting as an array that starts with the severity.
pub(super) fn setting(rule: &str, value: &Value) -> std::result::Result<Vec<Value>, String> {
    match value {
        Value::Array(items) if !items.is_empty() => Ok(items.clone()),
        Value::String(_) | Value::Number(_) => Ok(vec![value.clone()]),
        _ => Err(format!(
            "the value for `{rule}` must be a severity or an array"
        )),
    }
}

/// Parses JSON that has comments only in whole lines.
pub(crate) fn parse(text: &str) -> serde_json::Result<Value> {
    let plain: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    serde_json::from_str::<Value>(&plain.join("\n"))
}
