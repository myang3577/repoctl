//! The `[[allowlists]]` tables that the gitleaks `allowlists` rules add.

use std::collections::BTreeSet;
use toml::Table;

use crate::config::render_all;
use crate::config::render_tests::rule_of;
use crate::exceptions::Exceptions;
use crate::tools::TOOLS;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const EMBEDDED: &str = include_str!("../../tools/configs/gitleaks.repoctl.toml");

fn render(values: &[&str]) -> Result<String, Box<dyn std::error::Error>> {
    let rules = values
        .iter()
        .map(|value| rule_of("gitleaks", "allowlists", value))
        .collect::<Result<_, _>>()?;
    let exceptions = Exceptions {
        rules,
        ..Exceptions::default()
    };
    let mut rendered = render_all(TOOLS, &exceptions, &BTreeSet::new(), &[])?;
    Ok(rendered.remove("gitleaks").unwrap_or_default())
}

#[test]
fn no_rule_gives_the_embedded_gitleaks_config() -> TestResult {
    assert_eq!(render(&[])?, EMBEDDED);
    Ok(())
}

#[test]
fn an_entry_allows_exact_secrets_in_exact_paths_for_named_rules() -> TestResult {
    let text = render(&[
        "[{ paths = [\"data/a-1.json\"], secrets = [\"k+y.$(1)\"], rules = [\"generic-api-key\"], \
         reason = \"Generated ids.\" }]",
    ])?;
    assert!(text.starts_with(EMBEDDED), "{text}");
    let parsed: Table = text.parse()?;
    assert_eq!(parsed["extend"]["useDefault"].as_bool(), Some(true));
    let expected: Table = "description = \"Generated ids.\"\n\
                           condition = \"AND\"\n\
                           regexTarget = \"secret\"\n\
                           paths = ['^data/a-1\\.json$']\n\
                           regexes = ['^k\\+y\\.\\$\\(1\\)$']\n\
                           targetRules = [\"generic-api-key\"]\n"
        .parse()?;
    assert_eq!(parsed["allowlists"][0].as_table(), Some(&expected));
    Ok(())
}

#[test]
fn each_entry_of_each_rule_is_one_table_and_rules_is_optional() -> TestResult {
    let text = render(&[
        "[{ paths = [\"a\", \"b\"], secrets = [\"x\", \"y\"], reason = \"One.\" }]",
        "[{ paths = [\"c\"], secrets = [\"z\"], reason = \"Two.\" }]",
    ])?;
    let parsed: Table = text.parse()?;
    let tables = parsed["allowlists"]
        .as_array()
        .ok_or("no allowlists array")?;
    assert_eq!(tables.len(), 2, "{text}");
    assert_eq!(tables[0]["regexes"].as_array().map(Vec::len), Some(2));
    assert_eq!(tables[1]["description"].as_str(), Some("Two."));
    assert!(
        tables
            .iter()
            .all(|table| table.get("targetRules").is_none())
    );
    Ok(())
}
