use toml::{Table, Value};

use super::merge::merge;
use crate::error::{Fatal, Result};
use crate::exceptions::{FILE, Rule};
use crate::tools::{Config, Tool};

/// Returns the content of the generated file of `tool`: the embedded content, and the
/// merged rules as new tables at the end. The comments of the embedded content stay.
pub(super) fn render(tool: &Tool, config: &Config, rules: &[&Rule]) -> Result<String> {
    if rules.is_empty() {
        return Ok(config.content.to_owned());
    }
    let name = tool.name;
    let mut expected: Table = config.content.parse().map_err(|error| {
        Fatal::one(format!("the embedded config of {name} is invalid: {error}"))
    })?;
    let merged = merge(rules)?;
    let mut text = config.content.to_owned();
    let mut parents: Vec<&str> = Vec::new();
    for (key, _) in &merged {
        let (parent, _) = split(key)?;
        if !parents.contains(&parent) {
            parents.push(parent);
        }
    }
    for (key, value) in &merged {
        if lookup(&expected, key).is_some() {
            return Err(Fatal::one(format!(
                "{FILE}: [[rules]] {name} {key}: the generated config of repoctl already has \
                 this key"
            )));
        }
        insert(&mut expected, key, value.clone());
    }
    for parent in parents {
        text.push_str("\n[");
        text.push_str(parent);
        text.push_str("]\n");
        for (key, value) in &merged {
            if let Ok((owner, last)) = split(key)
                && owner == parent
            {
                text.extend([last, " = ", &value.to_string(), "\n"]);
            }
        }
    }
    // The text must be valid TOML and hold the embedded content and the new keys only.
    match text.parse::<Table>() {
        Ok(parsed) if parsed == expected => Ok(text),
        _ => Err(Fatal::one(format!(
            "{FILE}: the rules for {name} do not fit in the generated config of repoctl"
        ))),
    }
}

/// Splits a dotted key into the table path and the last name.
fn split(key: &str) -> Result<(&str, &str)> {
    key.rsplit_once('.')
        .ok_or_else(|| Fatal::one(format!("the rule key `{key}` has no table path")))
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
