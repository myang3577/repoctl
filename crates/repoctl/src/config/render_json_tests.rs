use toml::Table;

use super::render_all;
use super::render_json::parse;
use crate::exceptions::{Exceptions, Rule};
use crate::tools::TOOLS;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn rule(key: &str, value: &str) -> Result<Rule, Box<dyn std::error::Error>> {
    let table: Table = format!("value = {value}").parse()?;
    Ok(Rule {
        tool: "oxlint".to_owned(),
        key: key.to_owned(),
        value: table["value"].clone(),
    })
}

fn render(rules: Vec<Rule>) -> Result<String, String> {
    let exceptions = Exceptions {
        rules,
        ..Exceptions::default()
    };
    let mut rendered = render_all(TOOLS, &exceptions).map_err(|e| e.to_string())?;
    rendered
        .remove("oxlint")
        .ok_or_else(|| "no content".to_owned())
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
        if config.path.ends_with(".json") || config.path.ends_with(".jsonc") {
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
