use std::path::PathBuf;

use super::{Exceptions, FILE, Rule, Skip};
use crate::error::{Fatal, Result};
use crate::tools::{Scope, Tool};

/// Checks the entries against the tool table and the file list of the repository.
/// `files` is the full list, not a staged list.
pub(crate) fn validate(exceptions: &Exceptions, tools: &[Tool], files: &[PathBuf]) -> Result<()> {
    let mut problems = Vec::new();
    for skip in &exceptions.skips {
        problems.extend(skip_problem(skip, tools, files));
    }
    for rule in &exceptions.rules {
        problems.extend(rule_problem(rule, tools));
    }
    for (kind, names) in [
        ("words", &exceptions.words),
        ("licenses", &exceptions.licenses),
    ] {
        for (index, name) in names.iter().enumerate() {
            if names[..index].contains(name) {
                problems.push(format!(
                    "{FILE}: [[{kind}]] {name}: the entry is there two times"
                ));
            }
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(Fatal(problems))
    }
}

fn skip_problem(skip: &Skip, tools: &[Tool], files: &[PathBuf]) -> Option<String> {
    let shown = format!("{FILE}: [[skip]] {} {}", skip.tool, skip.path);
    let Some(tool) = tools.iter().find(|tool| tool.name == skip.tool) else {
        return Some(format!("{shown}: unknown tool `{}`", skip.tool));
    };
    if matches!(tool.scope, Scope::Directory { .. }) {
        return Some(format!(
            "{shown}: {} runs in directories and has no file list, so it cannot skip a path",
            tool.name
        ));
    }
    if files.iter().any(|file| skip.covers(file)) {
        return None;
    }
    let hint = if skip.path.ends_with('/') {
        ""
    } else {
        " A directory needs a trailing `/`."
    };
    Some(format!("{shown}: no file matches. Remove the entry.{hint}"))
}

fn rule_problem(rule: &Rule, tools: &[Tool]) -> Option<String> {
    let shown = format!("{FILE}: [[rules]] {} {}", rule.tool, rule.key);
    let Some(tool) = tools.iter().find(|tool| tool.name == rule.tool) else {
        return Some(format!("{shown}: unknown tool `{}`", rule.tool));
    };
    if tool.rule_keys.contains(&rule.key.as_str()) {
        return None;
    }
    let allowed = tool.rule_keys.join(", ");
    Some(format!(
        "{shown}: this key is not allowed for {}. Allowed keys: {}",
        tool.name,
        if allowed.is_empty() { "none" } else { &allowed }
    ))
}
