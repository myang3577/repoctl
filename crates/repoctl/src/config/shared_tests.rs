//! Two tools that use one generated file.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use toml::Table;

use super::{check_drift, check_others, render_all, write};
use crate::exceptions::{Exceptions, Rule};
use crate::select::Selection;
use crate::tools::Tool;
use crate::tools::fixtures::{BASE, MANAGED_SOURCE, config};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const FIRST: Tool = Tool {
    name: "first",
    source: MANAGED_SOURCE,
    config: Some(config("# repoctl generates this file.\na = 1\n")),
    others: &["demo.toml"],
    ..BASE
};

const SECOND: Tool = Tool {
    name: "second",
    ..FIRST
};

fn selections() -> Vec<Selection<'static>> {
    let mut selections = Vec::new();
    for tool in [&FIRST, &SECOND] {
        selections.push(Selection {
            directories: Vec::new(),
            arguments: Vec::new(),
            matched: Vec::new(),
            files: Vec::new(),
            tool,
        });
    }
    selections
}

fn rule(tool: &str, key: &str) -> Result<Rule, Box<dyn std::error::Error>> {
    let table: Table = "value = 1".parse()?;
    Ok(Rule {
        tool: tool.to_owned(),
        key: key.to_owned(),
        value: table["value"].clone(),
        files: None,
    })
}

#[test]
fn tools_with_one_path_get_the_same_content_with_the_rules_of_both() -> TestResult {
    let exceptions = Exceptions {
        rules: vec![rule("first", "b")?, rule("second", "c")?],
        ..Exceptions::default()
    };
    let rendered = render_all(&[FIRST, SECOND], &exceptions, &BTreeSet::new(), &[])
        .map_err(|e| e.to_string())?;
    assert_eq!(rendered["first"], rendered["second"]);
    assert!(
        rendered["first"].contains("b = 1\n"),
        "{}",
        rendered["first"]
    );
    assert!(
        rendered["first"].contains("c = 1\n"),
        "{}",
        rendered["first"]
    );
    Ok(())
}

#[test]
fn a_shared_file_is_checked_and_written_one_time() -> TestResult {
    let dir = tempfile::tempdir()?;
    let rendered = render_all(
        &[FIRST, SECOND],
        &Exceptions::default(),
        &BTreeSet::new(),
        &[],
    )
    .unwrap_or_default();
    let problems = check_drift(dir.path(), &selections(), &rendered, &[]);
    assert_eq!(problems.len(), 1, "{problems:?}");
    write(dir.path(), &selections(), &rendered, &[]).map_err(|e| e.to_string())?;
    assert_eq!(
        fs::read_to_string(dir.path().join("demo.toml"))?,
        rendered["first"]
    );
    assert_eq!(
        check_drift(dir.path(), &selections(), &rendered, &[]),
        Vec::<String>::new()
    );
    Ok(())
}

#[test]
fn another_config_of_a_shared_file_is_reported_one_time() -> TestResult {
    let dir = tempfile::tempdir()?;
    let files = [PathBuf::from("sub/demo.toml")];
    let problems = check_others(dir.path(), &selections(), &files);
    assert_eq!(problems.len(), 1, "{problems:?}");
    Ok(())
}
