use std::path::PathBuf;

use globset::Glob;

use super::{Allow, Exceptions, FILE, Rule, Skip};
use crate::error::{Fatal, Result};
use crate::tools::{AllowSupport, Scope, Tool};

/// Checks the entries against the tool table and the file lists of the repository.
/// `files` is the full list that the tools check, not a staged list. `listed` also has the
/// generated and vendored files, which gitleaks scans.
pub(crate) fn validate(
    exceptions: &Exceptions,
    tools: &[Tool],
    files: &[PathBuf],
    listed: &[PathBuf],
) -> Result<()> {
    let mut problems = Vec::new();
    for (index, skip) in exceptions.skips.iter().enumerate() {
        problems.extend(skip_problem(skip, tools, files));
        if exceptions.skips[..index].contains(skip) {
            problems.push(format!(
                "{FILE}: [[skip]] {} {}: the entry is there two times",
                skip.tool, skip.path
            ));
        }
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
        problems.extend(rule_problem(rule, tools, files, listed));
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

/// The rules of deptry. Each one names a package.
const DEPTRY_RULES: &[&str] = &["DEP001", "DEP002", "DEP003", "DEP004", "DEP005"];

/// The problems of one `allow` entry. `earlier` holds the entries before it.
fn allow_problems(
    allow: &Allow,
    earlier: &[Allow],
    tools: &[Tool],
    files: &[PathBuf],
) -> Vec<String> {
    let package = allow.package.as_deref().map(|name| format!(" {name}"));
    let shown = format!(
        "{FILE}: [[allow]] {} {} {}{}",
        allow.tool,
        allow.rule,
        allow.path,
        package.unwrap_or_default()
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
    let of_tool = match support {
        AllowSupport::Oxlint => oxlint_problems(tool, allow),
        AllowSupport::Deptry => deptry_problems(allow),
    };
    problems.extend(of_tool.iter().map(|problem| format!("{shown}: {problem}")));
    if earlier.contains(allow) {
        problems.push(format!("{shown}: the entry is there two times"));
    }
    problems
}

/// An oxlint entry names a rule that is on, and no package.
fn oxlint_problems(tool: &Tool, allow: &Allow) -> Vec<String> {
    let mut problems = Vec::new();
    if allow.package.is_some() {
        problems.push("`package` is for deptry only. Remove the key.".to_owned());
    }
    let config = tool.config.as_ref();
    problems.extend(config.and_then(|config| oxlint_rule_problem(config.content, &allow.rule)));
    problems
}

/// A deptry entry names a rule of deptry, the `pyproject.toml` of one project, and one
/// package. deptry gets the package as an argument, where `,`, `|`, and `=` are separators.
fn deptry_problems(allow: &Allow) -> Vec<String> {
    let mut problems = Vec::new();
    if !DEPTRY_RULES.contains(&allow.rule.as_str()) {
        problems.push(format!(
            "unknown rule. The rules of deptry: {}",
            DEPTRY_RULES.join(", ")
        ));
    }
    let manifest = std::path::Path::new(&allow.path);
    if allow.path.ends_with('/')
        || manifest
            .file_name()
            .is_none_or(|name| name != "pyproject.toml")
    {
        problems.push("`path` must be the `pyproject.toml` of the project".to_owned());
    }
    match &allow.package {
        None => {
            problems.push("missing key `package`: the package that the rule ignores".to_owned());
        }
        Some(name) if name.contains([',', '|', '=']) || name.contains(char::is_whitespace) => {
            problems.push("`package` must be one package name".to_owned());
        }
        Some(_) => {}
    }
    problems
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
                        name != "restriction"
                            && !matches!(value.as_str(), Some("off" | "allow"))
                            && value != 0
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
    let Some(tool) = tools.iter().find(|tool| tool.name == rule.tool) else {
        return Vec::new();
    };
    let shown = format!("{FILE}: [[rules]] {} {}", rule.tool, rule.key);
    let supports_overrides = tool.name != "knip"
        && tool
            .config
            .as_ref()
            .is_some_and(crate::tools::Config::is_json);
    if !supports_overrides {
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

fn bans_skip_problem(rule: &Rule, shown: &str) -> Option<String> {
    reasoned_tables_problem(rule, shown, "crate")
}

fn advisories_ignore_problem(rule: &Rule, shown: &str) -> Option<String> {
    reasoned_tables_problem(rule, shown, "id")
}

/// osv-scanner ignores the case of a key, so an entry with `id` and `ID` can hide either advisory.
fn ignored_vulns_problem(rule: &Rule, shown: &str) -> Option<String> {
    let entries = rule.value.as_array().into_iter().flatten();
    let mut keys = entries.filter_map(toml::Value::as_table).flatten();
    let is_known = |(key, value): (&String, &toml::Value)| match key.as_str() {
        "id" | "reason" => true,
        "effectiveUntil" => value.is_datetime(),
        _ => false,
    };
    advisories_ignore_problem(rule, shown).or_else(|| {
        (!keys.all(is_known)).then(|| {
            format!("{shown}: an entry can have only `id`, `reason`, and the date `effectiveUntil`")
        })
    })
}

/// An exception list of cargo-deny or osv-scanner is an array of tables. Each table has a
/// non-empty name key and a non-empty `reason`.
fn reasoned_tables_problem(rule: &Rule, shown: &str, name_key: &str) -> Option<String> {
    let message = format!(
        "{shown}: value must be an array of tables, each with a non-empty `{name_key}` and `reason`"
    );
    let Some(entries) = rule.value.as_array() else {
        return Some(message);
    };
    let text = |entry: &toml::Value, key: &str| {
        entry
            .get(key)
            .and_then(toml::Value::as_str)
            .is_some_and(|value| !value.trim().is_empty())
    };
    let valid = entries
        .iter()
        .all(|entry| entry.is_table() && text(entry, name_key) && text(entry, "reason"));
    (!valid).then_some(message)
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

fn rule_problem(
    rule: &Rule,
    tools: &[Tool],
    files: &[PathBuf],
    listed: &[PathBuf],
) -> Option<String> {
    let shown = format!("{FILE}: [[rules]] {} {}", rule.tool, rule.key);
    let Some(tool) = tools.iter().find(|tool| tool.name == rule.tool) else {
        return Some(format!("{shown}: unknown tool `{}`", rule.tool));
    };
    if tool.rule_keys.contains(&rule.key.as_str()) {
        return match (tool.name, rule.key.as_str()) {
            ("knip", _) => knip_problem(rule, files, &shown),
            ("cargo-deny", "bans.skip") => bans_skip_problem(rule, &shown),
            ("cargo-deny", "advisories.ignore") => advisories_ignore_problem(rule, &shown),
            ("osv-scanner", "IgnoredVulns") => ignored_vulns_problem(rule, &shown),
            ("gitleaks", "allowlists") => super::gitleaks::allowlists_problem(rule, listed, &shown),
            _ => None,
        };
    }
    let allowed = tool.rule_keys.join(", ");
    Some(format!(
        "{shown}: this key is not allowed for {}. Allowed keys: {}",
        tool.name,
        if allowed.is_empty() { "none" } else { &allowed }
    ))
}
