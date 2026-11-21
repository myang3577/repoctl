use std::collections::BTreeSet;
use toml::Table;

use super::{check_drift, render_all};
use crate::exceptions::{Exceptions, Rule};
use crate::python::Project;
use crate::select::Selection;
use crate::tools::fixtures::{BASE, MANAGED_SOURCE, config};
use crate::tools::{Config, TOOLS, Tool};

const EMBEDDED: &str = "# repoctl generates this file.\n\
                        line-length = 100\n\
                        \n\
                        [lint]\n\
                        # Why: a comment.\n\
                        select = [\"ALL\"]\n";

const TOOL: Tool = Tool {
    source: MANAGED_SOURCE,
    config: Some(config(EMBEDDED)),
    rule_keys: &[
        "extra.banned",
        "extra.other",
        "top.inner.value",
        "line-length",
        "lint",
        "lint.extra",
    ],
    ..BASE
};

pub(super) fn rule_of(
    tool: &str,
    key: &str,
    value: &str,
) -> Result<Rule, Box<dyn std::error::Error>> {
    let table: Table = format!("value = {value}").parse()?;
    Ok(Rule {
        tool: tool.to_owned(),
        key: key.to_owned(),
        value: table["value"].clone(),
        files: None,
    })
}

fn rule(key: &str, value: &str) -> Result<Rule, Box<dyn std::error::Error>> {
    rule_of("demo", key, value)
}

fn render(rules: Vec<Rule>) -> Result<String, String> {
    render_for(TOOL, rules)
}

fn render_for(tool: Tool, rules: Vec<Rule>) -> Result<String, String> {
    let exceptions = Exceptions {
        rules,
        ..Exceptions::default()
    };
    let mut rendered =
        render_all(&[tool], &exceptions, &BTreeSet::new(), &[]).map_err(|e| e.to_string())?;
    rendered
        .remove("demo")
        .ok_or_else(|| "no content".to_owned())
}

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn no_rule_gives_the_embedded_content() -> TestResult {
    assert_eq!(render(Vec::new())?, EMBEDDED);
    Ok(())
}

#[test]
fn a_rule_adds_a_table_and_keeps_the_comments() -> TestResult {
    let text = render(vec![rule(
        "extra.banned",
        "{ \"os.system\" = { msg = \"No\" } }",
    )?])?;
    assert!(text.starts_with(EMBEDDED));
    let parsed: Table = text.parse()?;
    assert_eq!(
        parsed["extra"]["banned"]["os.system"]["msg"].as_str(),
        Some("No")
    );
    assert_eq!(parsed["lint"]["select"].as_array().map(Vec::len), Some(1));
    Ok(())
}

#[test]
fn a_rule_can_extend_an_existing_table_without_repeating_its_header() -> TestResult {
    for content in [EMBEDDED, "[lint]\n# Why: a comment.\nselect = [\"ALL\"]\n"] {
        let tool = Tool {
            config: Some(config(content)),
            ..TOOL
        };
        let text = render_for(tool, vec![rule("lint.extra", "[\"one\"]")?])?;
        let parsed: Table = text.parse()?;
        assert_eq!(parsed["lint"]["extra"].as_array().map(Vec::len), Some(1));
        assert_eq!(parsed["lint"]["select"].as_array().map(Vec::len), Some(1));
        assert_eq!(text.matches("[lint]\n").count(), 1, "{text}");
        assert!(text.contains("# Why: a comment.\n"), "{text}");
    }
    Ok(())
}

#[test]
fn arrays_and_tables_with_the_same_key_are_joined() -> TestResult {
    let text = render(vec![
        rule("extra.banned", "[\"a\"]")?,
        rule("extra.other", "{ x = 1 }")?,
        rule("extra.banned", "[\"b\"]")?,
        rule("extra.other", "{ y = 2 }")?,
    ])?;
    let parsed: Table = text.parse()?;
    assert_eq!(parsed["extra"]["banned"].as_array().map(Vec::len), Some(2));
    assert_eq!(parsed["extra"]["other"].as_table().map(Table::len), Some(2));
    assert_eq!(text.matches("\n[extra]\n").count(), 1, "{text}");
    Ok(())
}

#[test]
fn a_duplicate_inner_key_is_an_error() -> TestResult {
    let error = render(vec![
        rule("extra.other", "{ x = 1 }")?,
        rule("extra.other", "{ x = 2 }")?,
    ])
    .err();
    assert!(error.is_some_and(|text| text.contains("inner key `x`")));
    Ok(())
}

#[test]
fn a_second_plain_value_is_an_error() -> TestResult {
    let error = render(vec![rule("extra.other", "1")?, rule("extra.other", "2")?]).err();
    assert!(error.is_some_and(|text| text.contains("not an array or a table")));
    Ok(())
}

#[test]
fn different_types_for_one_key_are_an_error() -> TestResult {
    let error = render(vec![rule("extra.other", "[1]")?, rule("extra.other", "1")?]).err();
    assert!(error.is_some_and(|text| text.contains("different types: array and integer")));
    Ok(())
}

#[test]
fn a_key_of_the_embedded_config_is_an_error() -> TestResult {
    for key in ["lint.select", "line-length", "lint"] {
        let error = render(vec![rule(key, "[1]")?]).err();
        assert!(error.is_some(), "{key}");
    }
    Ok(())
}

#[test]
fn a_top_level_key_goes_before_the_first_table() -> TestResult {
    let text = render(vec![rule("top", "1")?])?;
    let parsed: Table = text.parse()?;
    assert_eq!(parsed["top"].as_integer(), Some(1));
    assert!(text.find("top = 1") < text.find('['), "{text}");
    Ok(())
}

#[test]
fn a_new_table_path_is_created() -> TestResult {
    let text = render(vec![rule("top.inner.value", "1")?])?;
    let parsed: Table = text.parse()?;
    assert_eq!(parsed["top"]["inner"]["value"].as_integer(), Some(1));
    Ok(())
}

#[test]
fn new_keys_in_existing_tables_preserve_original_values() -> TestResult {
    let text = render(vec![rule("lint.new", "1")?])?;
    let parsed: Table = text.parse()?;
    assert_eq!(parsed["lint"]["new"].as_integer(), Some(1));
    assert_eq!(parsed["lint"]["select"][0].as_str(), Some("ALL"));
    Ok(())
}

#[test]
fn existing_nested_headers_can_be_extended_without_overwriting_values() -> TestResult {
    let tool = Tool {
        config: Some(config(
            "# repoctl generates this file.\n[lint.banned]\nx = 1\n",
        )),
        ..TOOL
    };
    let text = render_for(tool, vec![rule("lint.banned.y", "1")?])?;
    let parsed: Table = text.parse()?;
    assert_eq!(parsed["lint"]["banned"]["x"].as_integer(), Some(1));
    assert_eq!(parsed["lint"]["banned"]["y"].as_integer(), Some(1));
    assert_eq!(text.matches("[lint.banned]\n").count(), 1, "{text}");
    Ok(())
}

#[test]
fn drift_compares_with_the_content_that_has_the_rules() -> TestResult {
    let dir = tempfile::tempdir()?;
    let exceptions = Exceptions {
        rules: vec![rule("extra.banned", "[\"a\"]")?],
        ..Exceptions::default()
    };
    let rendered =
        render_all(&[TOOL], &exceptions, &BTreeSet::new(), &[]).map_err(|e| e.to_string())?;
    std::fs::write(dir.path().join("demo.toml"), EMBEDDED)?;
    let selections = [Selection {
        tool: &TOOL,
        files: Vec::new(),
        matched: Vec::new(),
        directories: Vec::new(),
        arguments: Vec::new(),
    }];
    assert_eq!(
        check_drift(dir.path(), &selections, &rendered, &[]).len(),
        1
    );
    std::fs::write(dir.path().join("demo.toml"), &rendered["demo"])?;
    assert_eq!(
        check_drift(dir.path(), &selections, &rendered, &[]).len(),
        0
    );
    Ok(())
}

#[test]
fn each_allowed_key_of_the_table_fits_in_its_config() -> TestResult {
    for tool in TOOLS {
        for key in tool.rule_keys {
            let exceptions = Exceptions {
                rules: vec![Rule {
                    tool: tool.name.to_owned(),
                    key: (*key).to_owned(),
                    value: toml::Value::Boolean(true),
                    files: None,
                }],
                ..Exceptions::default()
            };
            let rendered =
                render_all(TOOLS, &exceptions, &BTreeSet::new(), &[]).map_err(|e| e.to_string())?;
            let text = &rendered[tool.name];
            let json = tool.config.as_ref().is_some_and(Config::is_json);
            if json {
                assert!(super::render_json::parse(text).is_ok(), "{key}");
                assert!(text.starts_with("// repoctl generates this file."), "{key}");
            } else {
                assert!(text.parse::<Table>().is_ok(), "{key}");
                assert!(text.starts_with("# repoctl generates this file."), "{key}");
            }
        }
    }
    Ok(())
}

#[test]
fn the_rendered_content_has_lf_line_endings() -> TestResult {
    let tool = Tool {
        config: Some(config("# repoctl generates this file.\r\na = 1\r\n")),
        ..TOOL
    };
    let exceptions = Exceptions {
        rules: vec![rule("extra.banned", "[1]")?],
        ..Exceptions::default()
    };
    let rendered =
        render_all(&[tool], &exceptions, &BTreeSet::new(), &[]).map_err(|e| e.to_string())?;
    assert!(!rendered["demo"].contains('\r'));
    Ok(())
}

fn python(directory: &str, minor: u64) -> Project {
    Project {
        directory: directory.to_owned(),
        minor: Some(minor),
    }
}

#[test]
fn ruff_gets_the_paths_and_the_version_of_a_python_project() -> TestResult {
    let none = Exceptions::default();
    let projects = [python("python", 15)];
    let rendered =
        render_all(TOOLS, &none, &BTreeSet::new(), &projects).map_err(|e| e.to_string())?;
    let plain = render_all(TOOLS, &none, &BTreeSet::new(), &[]).map_err(|e| e.to_string())?;
    let text = &rendered["ruff"];
    assert_eq!(&rendered["ruff-format"], text);
    assert!(
        text.contains(
            "line-length = 100\n\
             # From each pyproject.toml: its directory, its `src` directory, and the lowest \
             Python of\n\
             # `requires-python`. ruff reads them only from a pyproject.toml next to this file.\n\
             src = [\"python\", \"python/src\"]\n\
             target-version = \"py315\"\n\
             \n\
             [lint]\n"
        ),
        "{text}"
    );
    assert!(!text.contains("per-file-target-version"), "{text}");
    for tool in TOOLS.iter().filter(|tool| tool.config.is_some()) {
        let ruff = matches!(tool.name, "ruff" | "ruff-format");
        assert_eq!(
            rendered[tool.name] != plain[tool.name],
            ruff,
            "{}",
            tool.name
        );
    }
    Ok(())
}

#[test]
fn ruff_gets_a_table_for_python_projects_with_different_versions() -> TestResult {
    let exceptions = Exceptions {
        rules: vec![rule_of(
            "ruff",
            "lint.flake8-tidy-imports.banned-api",
            "{ \"os.system\" = { msg = \"Use subprocess.run\" } }",
        )?],
        ..Exceptions::default()
    };
    let projects = [python("a", 12), python("b", 15)];
    let rendered =
        render_all(TOOLS, &exceptions, &BTreeSet::new(), &projects).map_err(|e| e.to_string())?;
    let text = &rendered["ruff"];
    assert!(
        text.contains("src = [\"a\", \"a/src\", \"b\", \"b/src\"]\n\n[lint]\n"),
        "{text}"
    );
    assert!(
        text.ends_with("\n[per-file-target-version]\n\"a/**\" = \"py312\"\n\"b/**\" = \"py315\"\n"),
        "{text}"
    );
    let parsed: Table = text.parse()?;
    assert!(!parsed.contains_key("target-version"), "{text}");
    assert!(
        parsed["lint"]["flake8-tidy-imports"]["banned-api"].is_table(),
        "{text}"
    );
    Ok(())
}
