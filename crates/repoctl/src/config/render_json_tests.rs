use super::render_all;
use super::render_json::parse;
use super::render_tests::rule_of;
use crate::exceptions::{Allow, Exceptions, Rule};
use crate::tools::TOOLS;
use std::collections::BTreeSet;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn rule(key: &str, value: &str) -> Result<Rule, Box<dyn std::error::Error>> {
    rule_of("oxlint", key, value)
}

fn render(rules: Vec<Rule>) -> Result<String, String> {
    let exceptions = Exceptions {
        rules,
        ..Exceptions::default()
    };
    match render_all(TOOLS, &exceptions, &BTreeSet::new(), &[]) {
        Ok(rendered) => Ok(rendered["oxlint"].clone()),
        Err(error) => Err(error.to_string()),
    }
}

pub(super) fn embedded() -> &'static str {
    TOOLS
        .iter()
        .find(|tool| tool.name == "oxlint")
        .and_then(|tool| tool.config.as_ref())
        .map_or("", |config| config.content)
}

#[test]
fn each_embedded_json_config_parses_without_whole_line_comments() {
    for tool in TOOLS {
        let Some(config) = &tool.config else { continue };
        if config.is_json() {
            assert!(parse(config.content).is_ok(), "{}", tool.name);
        }
    }
}

#[test]
fn no_rule_gives_the_embedded_content() -> TestResult {
    assert_eq!(render(Vec::new())?, embedded());
    Ok(())
}

#[test]
fn rules_are_added_in_file_order_and_the_comments_stay() -> TestResult {
    let text = render(vec![
        rule(
            "rules.eslint/no-restricted-imports",
            "[\"error\", { paths = [{ name = \"lodash\" }] }]",
        )?,
        rule("rules.typescript/no-restricted-types", "\"error\"")?,
    ])?;
    let first = text.find("\"eslint/no-restricted-imports\": [\"error\"");
    let second = text.find("\"typescript/no-restricted-types\": \"error\",");
    assert!(first.is_some_and(|first| second.is_some_and(|second| first < second)));
    assert!(text.contains("// Use named exports only."), "{text}");
    let parsed = parse(&text)?;
    assert_eq!(
        parsed["rules"]["eslint/no-restricted-imports"][1]["paths"][0]["name"],
        "lodash"
    );
    assert_eq!(parsed["rules"]["eslint/no-var"], "error");
    Ok(())
}

fn problem(rules: Vec<Rule>) -> String {
    render(rules).err().unwrap_or_default()
}

#[test]
fn a_second_entry_for_a_key_is_an_error() -> TestResult {
    let text = problem(vec![
        rule("rules.eslint/no-restricted-imports", "\"error\"")?,
        rule("rules.eslint/no-restricted-imports", "\"warn\"")?,
    ]);
    assert!(text.contains("a key can be set one time"), "{text}");
    Ok(())
}

#[test]
fn a_key_that_the_embedded_config_has_is_an_error() -> TestResult {
    let text = problem(vec![rule("rules.eslint/no-var", "\"off\"")?]);
    assert!(text.contains("already has this key"), "{text}");
    Ok(())
}

#[test]
fn a_key_without_an_object_or_with_an_unknown_object_is_an_error() -> TestResult {
    let text = problem(vec![rule("plugins", "[]")?]);
    assert!(text.contains("has no object"), "{text}");
    let text = problem(vec![rule("settings.a", "1")?]);
    assert!(text.contains("no object `settings`"), "{text}");
    Ok(())
}

fn scoped(key: &str, value: &str, files: &[&str]) -> Result<Rule, Box<dyn std::error::Error>> {
    let mut rule = rule(key, value)?;
    rule.files = Some(files.iter().map(|glob| (*glob).to_owned()).collect());
    Ok(rule)
}

const RESTRICT: &str = "eslint/no-restricted-imports";

#[test]
fn a_rule_with_files_is_a_last_override_and_the_comments_stay() -> TestResult {
    let text = render(vec![
        scoped(
            &format!("rules.{RESTRICT}"),
            "[\"error\", { patterns = [{ group = [\"**/features/**\"] }] }]",
            &["src/components/**"],
        )?,
        scoped(
            &format!("rules.{RESTRICT}"),
            "\"error\"",
            &["src/lib/**", "src/util/**"],
        )?,
    ])?;
    assert!(
        text.contains("// Tool config files must use a default export."),
        "{text}"
    );
    let parsed = parse(&text)?;
    let embedded = parse(embedded())?;
    let overrides = parsed["overrides"].as_array().ok_or("no overrides")?;
    let before = embedded["overrides"]
        .as_array()
        .ok_or("no overrides")?
        .len();
    assert_eq!(overrides.len(), before + 2);
    assert_eq!(
        overrides[..before],
        embedded["overrides"].as_array().ok_or("none")?[..]
    );
    assert_eq!(overrides[before]["files"][0], "src/components/**");
    assert_eq!(
        overrides[before]["rules"][RESTRICT][1]["patterns"][0]["group"][0],
        "**/features/**"
    );
    assert_eq!(overrides[before + 1]["files"][1], "src/util/**");
    assert_eq!(parsed["rules"], embedded["rules"]);
    Ok(())
}

/// The override that the entries give for `key`, with one global entry and one with files.
fn merged(
    key: &str,
    global: &str,
    scoped: &str,
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let path = format!("rules.{key}");
    let text = render(vec![rule(&path, global)?, scoped_rule(&path, scoped)?])?;
    let parsed = parse(&text)?;
    assert_eq!(parsed["rules"][key], rule_json(global)?);
    let last = parsed["overrides"]
        .as_array()
        .and_then(|all| all.last())
        .ok_or("none")?;
    Ok(last["rules"][key].clone())
}

fn scoped_rule(key: &str, value: &str) -> Result<Rule, Box<dyn std::error::Error>> {
    scoped(key, value, &["src/**"])
}

fn rule_json(value: &str) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    Ok(serde_json::to_value(rule("rules.x", value)?.value)?)
}

#[test]
fn the_override_has_the_paths_and_patterns_of_the_global_entry_first() -> TestResult {
    let result = merged(
        RESTRICT,
        "[\"error\", { paths = [{ name = \"a\" }], patterns = [\"**/old/**\"] }]",
        "[\"warn\", { paths = [{ name = \"b\" }], patterns = [{ group = [\"**/features/**\"] }] }]",
    )?;
    assert_eq!(result[0], "warn");
    assert_eq!(
        result[1]["paths"],
        serde_json::json!([{ "name": "a" }, { "name": "b" }])
    );
    assert_eq!(
        result[1]["patterns"],
        serde_json::json!(["**/old/**", { "group": ["**/features/**"] }])
    );
    Ok(())
}

#[test]
fn the_override_keeps_the_options_that_only_one_entry_has() -> TestResult {
    let result = merged(
        RESTRICT,
        "[\"error\", { paths = [{ name = \"a\" }] }]",
        "[\"error\", { patterns = [\"x\"] }]",
    )?;
    assert_eq!(result[1]["paths"], serde_json::json!([{ "name": "a" }]));
    assert_eq!(result[1]["patterns"], serde_json::json!(["x"]));
    let result = merged(RESTRICT, "[\"error\", { paths = [\"a\"] }]", "\"warn\"")?;
    assert_eq!(result, serde_json::json!(["warn", { "paths": ["a"] }]));
    Ok(())
}

#[test]
fn the_override_has_the_globals_of_the_global_entry_first() -> TestResult {
    let result = merged(
        "eslint/no-restricted-globals",
        "[\"error\", \"event\", { name = \"self\" }]",
        "[\"warn\", \"window\"]",
    )?;
    assert_eq!(
        result,
        serde_json::json!(["warn", "event", { "name": "self" }, "window"])
    );
    Ok(())
}

#[test]
fn the_override_has_the_types_of_both_entries_and_the_types_of_the_files_win() -> TestResult {
    let result = merged(
        "typescript/no-restricted-types",
        "[\"error\", { types = { A = \"global\", B = \"global\" } }]",
        "[\"warn\", { types = { B = \"scoped\", C = \"scoped\" } }]",
    )?;
    assert_eq!(result[0], "warn");
    assert_eq!(
        result[1]["types"],
        serde_json::json!({ "A": "global", "B": "scoped", "C": "scoped" })
    );
    Ok(())
}

#[test]
fn options_that_are_not_an_object_cannot_be_merged() -> TestResult {
    let key = format!("rules.{RESTRICT}");
    let text = problem(vec![
        rule(&key, "[\"error\", 1]")?,
        scoped_rule(&key, "[\"error\", 2]")?,
    ]);
    assert!(text.contains("must be an object"), "{text}");
    Ok(())
}

#[test]
fn two_entries_with_the_same_key_and_files_are_an_error() -> TestResult {
    let key = format!("rules.{RESTRICT}");
    let text = problem(vec![
        scoped(&key, "\"error\"", &["src/**"])?,
        scoped(&key, "\"warn\"", &["src/**"])?,
    ]);
    assert!(text.contains("the same key and the same `files`"), "{text}");
    Ok(())
}

#[test]
fn files_for_a_key_outside_rules_is_an_error() -> TestResult {
    let text = problem(vec![scoped("settings.a", "1", &["src/**"])?]);
    assert!(
        text.contains("only for a key of the object `rules`"),
        "{text}"
    );
    Ok(())
}

fn allow(rule: &str, path: &str) -> Allow {
    Allow {
        tool: "oxlint".to_owned(),
        rule: rule.to_owned(),
        path: path.to_owned(),
        package: None,
    }
}

fn render_allows(rules: Vec<Rule>, allows: Vec<Allow>) -> Result<String, String> {
    let exceptions = Exceptions {
        rules,
        allows,
        ..Exceptions::default()
    };
    render_all(TOOLS, &exceptions, &BTreeSet::new(), &[])
        .map(|rendered| rendered["oxlint"].clone())
        .map_err(|error| error.to_string())
}

#[test]
fn an_allow_is_an_override_for_the_path_after_the_embedded_ones() -> TestResult {
    let text = render_allows(
        Vec::new(),
        vec![allow(
            "eslint/no-console",
            "src/server/observability/server-logger.ts",
        )],
    )?;
    let line = "    {\"files\":[\"src/server/observability/server-logger.ts\"],\
                \"rules\":{\"eslint/no-console\":\"off\"}}\n  ]";
    assert!(text.contains(line), "{text}");
    assert!(text.contains("\"vitest/require-hook\""), "{text}");
    Ok(())
}

#[test]
fn allows_for_one_rule_are_one_override_in_file_order_and_follow_the_rules() -> TestResult {
    let key = "rules.eslint/no-restricted-globals";
    let text = render_allows(
        vec![scoped(key, "[\"error\", \"name\"]", &["src/**"])?],
        vec![
            allow("eslint/no-console", "src/b.ts"),
            allow("eslint/no-var", "lib/"),
            allow("eslint/no-console", "src/a.ts"),
        ],
    )?;
    assert!(
        text.contains(
            "{\"files\":[\"src/b.ts\",\"src/a.ts\"],\"rules\":{\"eslint/no-console\":\"off\"}}"
        ),
        "{text}"
    );
    assert!(text.contains("{\"files\":[\"lib/**\"],\"rules\":{\"eslint/no-var\":\"off\"}}"));
    let scoped_at = text.find("\"name\"]}}");
    let console_at = text.find("\"eslint/no-console\":\"off\"");
    assert!(scoped_at.is_some_and(|rules| console_at.is_some_and(|allow| rules < allow)));
    assert_eq!(
        text,
        render_allows(
            vec![scoped(key, "[\"error\", \"name\"]", &["src/**"])?],
            vec![
                allow("eslint/no-console", "src/b.ts"),
                allow("eslint/no-var", "lib/"),
                allow("eslint/no-console", "src/a.ts"),
            ],
        )?
    );
    Ok(())
}
