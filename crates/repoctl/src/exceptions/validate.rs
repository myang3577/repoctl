use std::path::PathBuf;

use globset::Glob;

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
        problems.extend(rule_problem(rule, tools, files));
        problems.extend(files_problems(rule, tools, files));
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

/// The problems of the `files` globs of a rule. A glob that matches no file is stale, as
/// for `skip`. The other problems of the rule are in `rule_problem`.
fn files_problems(rule: &Rule, tools: &[Tool], files: &[PathBuf]) -> Vec<String> {
    let Some(globs) = &rule.files else {
        return Vec::new();
    };
    let shown = format!("{FILE}: [[rules]] {} {}", rule.tool, rule.key);
    let json = tools
        .iter()
        .find(|tool| tool.name == rule.tool)
        .and_then(|tool| tool.config.as_ref())
        .is_some_and(crate::tools::Config::is_json);
    if !json {
        return vec![format!(
            "{shown}: `files` works only for a tool with a JSON config, because it makes an \
             override"
        )];
    }
    let mut problems = Vec::new();
    for glob in globs {
        match Glob::new(glob) {
            Err(error) => problems.push(format!("{shown}: invalid glob `{glob}`: {error}")),
            Ok(compiled) => {
                let matcher = compiled.compile_matcher();
                if !files.iter().any(|file| matcher.is_match(file)) {
                    problems.push(format!(
                        "{shown}: the glob `{glob}` matches no file. Remove it."
                    ));
                }
            }
        }
    }
    problems
}

fn knip_problem(rule: &Rule, files: &[PathBuf], shown: &str) -> Option<String> {
    let Some(values) = rule.value.as_array() else {
        return Some(format!(
            "{shown}: value must be an array of non-empty strings"
        ));
    };
    for value in values {
        let Some(value) = value.as_str().filter(|value| !value.trim().is_empty()) else {
            return Some(format!(
                "{shown}: value must be an array of non-empty strings"
            ));
        };
        if rule.key == "ignoreBinaries"
            && value.contains([
                '*', '?', '[', ']', '{', '}', '(', ')', '!', '+', '@', '/', '\\',
            ])
        {
            return Some(format!(
                "{shown}: `{value}` must be an explicit binary name, not a pattern or path"
            ));
        }
        if rule.key == "entry" {
            let problem = entry_problem(value, files, shown);
            if problem.is_some() {
                return problem;
            }
        }
    }
    None
}

fn entry_problem(value: &str, files: &[PathBuf], shown: &str) -> Option<String> {
    let path = std::path::Path::new(value);
    if !files.iter().any(|file| file == path) || !crate::config::knip::source(path) {
        return Some(format!(
            "{shown}: `{value}` must name a discovered JavaScript or TypeScript file, \
             relative to the repository root (not a glob)"
        ));
    }
    let owned = files.iter().any(|file| {
        file.file_name().is_some_and(|name| name == "package.json")
            && file
                .parent()
                .is_some_and(|package| path.starts_with(package))
    });
    if !owned {
        return Some(format!(
            "{shown}: `{value}` has no discovered owning package.json"
        ));
    }
    None
}

fn rule_problem(rule: &Rule, tools: &[Tool], files: &[PathBuf]) -> Option<String> {
    let shown = format!("{FILE}: [[rules]] {} {}", rule.tool, rule.key);
    let Some(tool) = tools.iter().find(|tool| tool.name == rule.tool) else {
        return Some(format!("{shown}: unknown tool `{}`", rule.tool));
    };
    if tool.rule_keys.contains(&rule.key.as_str()) {
        return if tool.name == "knip" {
            knip_problem(rule, files, &shown)
        } else {
            None
        };
    }
    let allowed = tool.rule_keys.join(", ");
    Some(format!(
        "{shown}: this key is not allowed for {}. Allowed keys: {}",
        tool.name,
        if allowed.is_empty() { "none" } else { &allowed }
    ))
}
