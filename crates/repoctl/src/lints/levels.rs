use toml::{Table, Value};

/// The order of the lint levels, from the weakest.
const LEVELS: [&str; 4] = ["allow", "warn", "deny", "forbid"];

/// A lint setting: the level, and the priority if the entry has one.
struct Setting<'a> {
    level: &'a str,
    priority: Option<i64>,
}

fn setting(value: &Value) -> Option<Setting<'_>> {
    match value {
        Value::String(level) => Some(Setting {
            level,
            priority: None,
        }),
        Value::Table(table) => {
            let priority = match table.get("priority") {
                None => None,
                Some(value) => Some(value.as_integer()?),
            };
            Some(Setting {
                level: table.get("level")?.as_str()?,
                priority,
            })
        }
        _ => None,
    }
}

fn rank(level: &str) -> Option<usize> {
    LEVELS.iter().position(|known| *known == level)
}

/// Compares the lint tables `actual` (the `[lints]` table of a manifest, or none) with the
/// `required` tables. `table` names the table in messages, such as `workspace.lints`.
/// Returns one problem for each lint that is missing, weaker, or has another priority.
pub(super) fn compare(
    file: &str,
    table: &str,
    required: &Table,
    actual: Option<&Table>,
) -> Vec<String> {
    let mut problems = Vec::new();
    for (group, lints) in required {
        let Some(lints) = lints.as_table() else {
            continue;
        };
        let have = actual
            .and_then(|actual| actual.get(group))
            .and_then(Value::as_table);
        for (lint, needed) in lints {
            let place = format!("{file}: [{table}.{group}] `{lint}`");
            let Some(need) = setting(needed) else {
                continue;
            };
            let Some(found) = have.and_then(|have| have.get(lint)) else {
                problems.push(format!("{place} is missing. Add `{lint} = {needed}`."));
                continue;
            };
            let Some(has) = setting(found) else {
                problems.push(format!("{place} has a value that repoctl cannot read."));
                continue;
            };
            match (rank(has.level), rank(need.level)) {
                (Some(has_rank), Some(need_rank)) if has_rank >= need_rank => {}
                (Some(_), _) => problems.push(format!(
                    "{place} is \"{}\". It must be \"{}\" or higher.",
                    has.level, need.level
                )),
                (None, _) => {
                    problems.push(format!("{place} has the unknown level \"{}\".", has.level));
                }
            }
            if let Some(priority) = need.priority
                && has.priority.unwrap_or(0) != priority
            {
                problems.push(format!(
                    "{place} has the priority {}. It must be {priority}.",
                    has.priority.unwrap_or(0)
                ));
            }
        }
    }
    problems
}
