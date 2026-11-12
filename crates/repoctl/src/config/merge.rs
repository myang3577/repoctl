use toml::Value;

use crate::error::{Fatal, Result};
use crate::exceptions::{FILE, Rule};

/// Merges the rules of one tool that have the same key. Returns one value for each key,
/// in the order of the first entry of the key.
///
/// - Arrays are joined.
/// - Tables are joined. The same inner key in two entries is an error.
/// - For other values, a second entry for the key is an error.
/// - Values of different types are an error.
pub(super) fn merge(rules: &[&Rule]) -> Result<Vec<(String, Value)>> {
    let mut merged: Vec<(String, Value)> = Vec::new();
    for rule in rules {
        let Some((_, existing)) = merged.iter_mut().find(|(key, _)| *key == rule.key) else {
            merged.push((rule.key.clone(), rule.value.clone()));
            continue;
        };
        join(existing, &rule.value)
            .map_err(|reason| Fatal::one(format!("{FILE}: [[rules]] {}: {reason}", rule.key)))?;
    }
    Ok(merged)
}

fn join(existing: &mut Value, next: &Value) -> std::result::Result<(), String> {
    match (existing, next) {
        (Value::Array(items), Value::Array(more)) => items.extend(more.iter().cloned()),
        (Value::Table(table), Value::Table(more)) => {
            for (name, value) in more {
                if table.insert(name.clone(), value.clone()).is_some() {
                    return Err(format!("two entries set the inner key `{name}`"));
                }
            }
        }
        (existing, next) if existing.same_type(next) => {
            return Err("a second entry for a key that is not an array or a table".to_owned());
        }
        (existing, next) => {
            return Err(format!(
                "entries have different types: {} and {}",
                existing.type_str(),
                next.type_str()
            ));
        }
    }
    Ok(())
}
