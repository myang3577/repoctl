use std::path::PathBuf;

use globset::Glob;

use super::{Allow, Exceptions, FILE, Rule, Skip};
use crate::error::{Fatal, Result};
use crate::tools::{AllowSupport, Scope, Tool};

/// Checks the entries against the tool table and the file list of the repository.
/// `files` is the full list, not a staged list.
pub(crate) fn validate(exceptions: &Exceptions, tools: &[Tool], files: &[PathBuf]) -> Result<()> {
    let mut problems = Vec::new();
    for skip in &exceptions.skips {
        problems.extend(skip_problem(skip, tools, files));
    }
    for (index, allow) in exceptions.allows.iter().enumerate() {
        problems.extend(allow_problems(
            allow,
            &exceptions.allows[..index],
            tools,
            files,
        ));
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

/// The problems of one `allow` entry. `earlier` holds the entries before it.
fn allow_problems(
    allow: &Allow,
    earlier: &[Allow],
    tools: &[Tool],
    files: &[PathBuf],
) -> Vec<String> {
    let shown = format!(
        "{FILE}: [[allow]] {} {} {}",
        allow.tool, allow.rule, allow.path
    );
    let Some(tool) = tools.iter().find(|tool| tool.name == allow.tool) else {
        return vec![format!("{shown}: unknown tool `{}`", allow.tool)];
    };
    let Some(support) = tool.allow else {
        let names: Vec<&str> = tools
            .iter()
            .filter(|other| other.allow.is_some())
            .map(|other| other.name)
            .collect();
        return vec![format!(
            "{shown}: {} does not support `allow`. Tools that support it: {}",
            tool.name,
            names.join(", ")
        )];
    };
    let mut problems = Vec::new();
    if !files.iter().any(|file| allow.covers(file)) {
        let hint = if allow.path.ends_with('/') {
            ""
        } else {
            " A directory needs a trailing `/`."
        };
        problems.push(format!("{shown}: no file matches. Remove the entry.{hint}"));
    }
    if let Some(problem) = tool
        .config
        .as_ref()
        .and_then(|config| rule_off_problem(support, config.content, &allow.rule))
    {
        problems.push(format!("{shown}: {problem}"));
    }
    if earlier.iter().any(|other| {
        other.tool == allow.tool && other.rule == allow.rule && other.path == allow.path
    }) {
        problems.push(format!("{shown}: the entry is there two times"));
    }
    problems
}

/// Why `rule` is not on in the embedded config, or None when it is on.
fn rule_off_problem(support: AllowSupport, content: &str, rule: &str) -> Option<String> {
    match support {
        AllowSupport::Oxlint => oxlint_rule_problem(content, rule),
    }
}

/// An oxlint rule is on when its entry in `rules` is not `off`. A rule without an entry is on
/// through its category when its plugin is on and a category other than `restriction` is on.
/// repoctl has no list of the category of each rule, so it cannot be more exact.
fn oxlint_rule_problem(content: &str, rule: &str) -> Option<String> {
    let config = crate::config::parse_json(content).ok()?;
    let severity =
        config
            .get("rules")
            .and_then(|rules| rules.get(rule))
            .map(|setting| match setting {
                serde_json::Value::Array(items) => items.first().unwrap_or(setting),
                other => other,
            });
    match severity {
        Some(value) if matches!(value.as_str(), Some("off" | "allow")) || value == 0 => {
            Some("the rule is off in the generated config. Remove the entry.".to_owned())
        }
        Some(_) => None,
        None => {
            let plugin = rule.split_once('/').map_or("eslint", |(plugin, _)| plugin);
            let plugin_on = config
                .get("plugins")
                .and_then(serde_json::Value::as_array)
                .is_some_and(|plugins| plugins.iter().any(|found| found.as_str() == Some(plugin)));
            let category_on = config
                .get("categories")
                .and_then(serde_json::Value::as_object)
                .is_some_and(|categories| {
                    categories.iter().any(|(name, value)| {
                        name != "restriction" && !matches!(value.as_str(), Some("off" | "allow"))
                    })
                });
            (!(plugin_on && category_on)).then(|| {
                format!(
                    "the generated config does not turn on `{rule}`: it has no entry for it, and \
                     its plugin or category is off. Remove the entry."
                )
            })
        }
    }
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
