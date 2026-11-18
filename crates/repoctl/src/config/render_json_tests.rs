use super::render_all;
use super::render_json::parse;
use super::render_tests::rule_of;
use crate::exceptions::{Exceptions, Rule};
use crate::tools::TOOLS;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn rule(key: &str, value: &str) -> Result<Rule, Box<dyn std::error::Error>> {
    rule_of("oxlint", key, value)
}

fn render(rules: Vec<Rule>) -> Result<String, String> {
    let exceptions = Exceptions {
        rules,
        ..Exceptions::default()
    };
    match render_all(TOOLS, &exceptions) {
        Ok(rendered) => Ok(rendered["oxlint"].clone()),
        Err(error) => Err(error.to_string()),
    }
}

fn embedded() -> &'static str {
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

#[test]
fn a_global_rule_and_a_rule_with_files_for_one_key_are_both_kept() -> TestResult {
    let key = format!("rules.{RESTRICT}");
    let text = render(vec![
        rule(&key, "\"error\"")?,
        scoped(&key, "\"warn\"", &["src/**"])?,
    ])?;
    let parsed = parse(&text)?;
    assert_eq!(parsed["rules"][RESTRICT], "error");
    let last = parsed["overrides"].as_array().and_then(|all| all.last());
    assert_eq!(
        last.map(|entry| &entry["rules"][RESTRICT]),
        Some(&"warn".into())
    );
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
