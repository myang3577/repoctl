use std::collections::BTreeSet;
use toml::Table;

use super::render_all;
use crate::exceptions::{Exceptions, Rule};
use crate::tools::TOOLS;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn render(tool: &str, exceptions: &Exceptions) -> Result<String, String> {
    let mut rendered =
        render_all(TOOLS, exceptions, &BTreeSet::new(), &[]).map_err(|e| e.to_string())?;
    rendered.remove(tool).ok_or_else(|| "no content".to_owned())
}

fn words(names: &[&str]) -> Exceptions {
    Exceptions {
        words: names.iter().map(|name| (*name).to_owned()).collect(),
        ..Exceptions::default()
    }
}

fn licenses(names: &[&str]) -> Exceptions {
    Exceptions {
        licenses: names.iter().map(|name| (*name).to_owned()).collect(),
        ..Exceptions::default()
    }
}

#[test]
fn a_word_is_an_accepted_word_and_an_accepted_identifier() -> TestResult {
    let text = render("typos", &words(&["example", "Example_Id_18"]))?;
    let parsed: Table = text.parse()?;
    for list in ["extend-words", "extend-identifiers"] {
        assert_eq!(
            parsed["default"][list]["example"].as_str(),
            Some("example"),
            "{list}"
        );
        assert_eq!(
            parsed["default"][list]["Example_Id_18"].as_str(),
            Some("Example_Id_18"),
            "{list}"
        );
    }
    assert_eq!(
        parsed["default"]["extend-words"]["CPY"].as_str(),
        Some("CPY")
    );
    assert!(text.starts_with("# repoctl generates this file."));
    Ok(())
}

#[test]
fn no_word_gives_the_embedded_typos_config() -> TestResult {
    let text = render("typos", &Exceptions::default())?;
    let parsed: Table = text.parse()?;
    assert_eq!(
        parsed["default"]["extend-words"]["CPY"].as_str(),
        Some("CPY")
    );
    Ok(())
}

#[test]
fn a_license_is_added_to_the_allowed_list() -> TestResult {
    let text = render("cargo-deny", &licenses(&["Unicode-3.0"]))?;
    let parsed: Table = text.parse()?;
    let allowed: Vec<&str> = parsed["licenses"]["allow"]
        .as_array()
        .map(|list| list.iter().filter_map(toml::Value::as_str).collect())
        .unwrap_or_default();
    assert_eq!(
        allowed,
        ["Apache-2.0", "MIT", "Unlicense", "Zlib", "Unicode-3.0"]
    );
    assert_eq!(
        parsed["licenses"]["private"]["ignore"].as_bool(),
        Some(true)
    );
    assert_eq!(parsed["bans"]["wildcards"].as_str(), Some("deny"));
    Ok(())
}

#[test]
fn a_license_that_the_base_list_has_is_an_error() {
    let error = render("cargo-deny", &licenses(&["MIT"])).err();
    assert!(
        error.is_some_and(|text| text.contains("already allows this license")),
        "an allowed license"
    );
}

#[test]
fn a_clippy_rule_is_a_top_level_key() -> TestResult {
    let table: Table =
        "x = [{ path = \"std::collections::HashMap\", reason = \"Use BTreeMap\" }]".parse()?;
    let value = table["x"].clone();
    let exceptions = Exceptions {
        rules: vec![Rule {
            tool: "clippy".to_owned(),
            key: "disallowed-types".to_owned(),
            value,
            files: None,
        }],
        ..Exceptions::default()
    };
    let text = render("clippy", &exceptions)?;
    let parsed: Table = text.parse()?;
    assert_eq!(
        parsed["disallowed-types"][0]["path"].as_str(),
        Some("std::collections::HashMap")
    );
    Ok(())
}
