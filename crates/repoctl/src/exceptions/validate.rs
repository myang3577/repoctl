use std::path::PathBuf;

use super::{Exceptions, FILE};
use crate::error::{Fatal, Result};
use crate::tools::Tool;

/// Checks the entries against the tool table and the file list of the repository.
/// `files` is the full list, not a staged list.
pub(crate) fn validate(exceptions: &Exceptions, tools: &[Tool], files: &[PathBuf]) -> Result<()> {
    let mut problems = Vec::new();
    for skip in &exceptions.skips {
        let shown = format!("{FILE}: [[skip]] {} {}", skip.tool, skip.path);
        if !tools.iter().any(|tool| tool.name == skip.tool) {
            problems.push(format!("{shown}: unknown tool `{}`", skip.tool));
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
    if problems.is_empty() {
        Ok(())
    } else {
        Err(Fatal(problems))
    }
}
