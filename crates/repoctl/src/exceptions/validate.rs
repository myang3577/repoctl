use std::path::PathBuf;

use super::{Exceptions, FILE};
use crate::error::{Fatal, Result};
use crate::tools::{Scope, Tool};

/// Checks the entries against the tool table and the file list of the repository.
/// `files` is the full list, not a staged list.
pub(crate) fn validate(exceptions: &Exceptions, tools: &[Tool], files: &[PathBuf]) -> Result<()> {
    let mut problems = Vec::new();
    for skip in &exceptions.skips {
        let shown = format!("{FILE}: [[skip]] {} {}", skip.tool, skip.path);
        let Some(tool) = tools.iter().find(|tool| tool.name == skip.tool) else {
            problems.push(format!("{shown}: unknown tool `{}`", skip.tool));
            continue;
        };
        if matches!(tool.scope, Scope::Directory { .. }) {
            problems.push(format!(
                "{shown}: {} runs in directories and has no file list, so it cannot skip a path",
                tool.name
            ));
        } else if !files.iter().any(|file| skip.covers(file)) {
            let hint = if skip.path.ends_with('/') {
                ""
            } else {
                " A directory needs a trailing `/`."
            };
            problems.push(format!("{shown}: no file matches. Remove the entry.{hint}"));
        }
    }
    for rule in &exceptions.rules {
        let shown = format!("{FILE}: [[rules]] {} {}", rule.tool, rule.key);
        let Some(tool) = tools.iter().find(|tool| tool.name == rule.tool) else {
            problems.push(format!("{shown}: unknown tool `{}`", rule.tool));
            continue;
        };
        if !tool.rule_keys.contains(&rule.key.as_str()) {
            let allowed = tool.rule_keys.join(", ");
            problems.push(format!(
                "{shown}: this key is not allowed for {}. Allowed keys: {}",
                tool.name,
                if allowed.is_empty() { "none" } else { &allowed }
            ));
        }
    }
    for (kind, names) in [
        ("word", &exceptions.words),
        ("license", &exceptions.licenses),
    ] {
        for (index, name) in names.iter().enumerate() {
            if names[..index].contains(name) {
                problems.push(format!(
                    "{FILE}: [[{kind}s]] {name}: the entry is there two times"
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
