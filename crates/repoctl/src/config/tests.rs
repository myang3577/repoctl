use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::select::Selection;
use crate::tools::fixtures::{BASE, MANAGED_SOURCE, config};
use crate::tools::{Markers, Scope, Tool};

use super::{Rendered, check_drift, check_others, render_all, write};
use crate::exceptions::Exceptions;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const TOOL: Tool = Tool {
    source: MANAGED_SOURCE,
    config: Some(config("# repoctl generates this file.\na = 1\n")),
    others: &["demo.toml", ".demo.toml", "pyproject.toml:tool.demo"],
    ..BASE
};

fn rendered(tool: &Tool) -> Rendered {
    render_all(
        std::slice::from_ref(tool),
        &Exceptions::default(),
        &BTreeSet::new(),
        &[],
    )
    .unwrap_or_default()
}

fn selection(tool: &Tool) -> Vec<Selection<'_>> {
    vec![Selection {
        tool,
        files: Vec::new(),
        matched: Vec::new(),
        directories: Vec::new(),
        arguments: Vec::new(),
    }]
}

/// The drift problems of the demo tool in `root`.
fn drift(root: &Path) -> Vec<String> {
    check_drift(root, &selection(&TOOL), &rendered(&TOOL), &[])
}

fn paths(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(PathBuf::from).collect()
}

fn others(root: &Path, files: &[&str]) -> Vec<String> {
    check_others(root, &selection(&TOOL), &paths(files))
}

#[test]
fn a_missing_file_is_drift() -> TestResult {
    let dir = tempfile::tempdir()?;
    let problems = drift(dir.path());
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("demo.toml is missing"));
    assert!(problems[0].contains("repoctl fix"));
    Ok(())
}

#[test]
fn a_different_file_is_drift() -> TestResult {
    let dir = tempfile::tempdir()?;
    fs::write(dir.path().join("demo.toml"), "a = 2\n")?;
    let problems = drift(dir.path());
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("demo.toml differs"));
    Ok(())
}

#[test]
fn an_equal_file_is_not_drift() -> TestResult {
    let dir = tempfile::tempdir()?;
    fs::write(
        dir.path().join("demo.toml"),
        "# repoctl generates this file.\na = 1\n",
    )?;
    assert_eq!(drift(dir.path()), Vec::<String>::new());
    Ok(())
}

#[test]
fn different_line_endings_are_not_drift() -> TestResult {
    let dir = tempfile::tempdir()?;
    fs::write(
        dir.path().join("demo.toml"),
        "# repoctl generates this file.\r\na = 1\r\n",
    )?;
    assert_eq!(drift(dir.path()), Vec::<String>::new());
    Ok(())
}

#[test]
fn write_creates_and_overwrites_the_file() -> TestResult {
    let dir = tempfile::tempdir()?;
    write(dir.path(), &selection(&TOOL), &rendered(&TOOL), &[]).map_err(|e| e.to_string())?;
    fs::write(dir.path().join("demo.toml"), "changed")?;
    write(dir.path(), &selection(&TOOL), &rendered(&TOOL), &[]).map_err(|e| e.to_string())?;
    assert_eq!(
        fs::read_to_string(dir.path().join("demo.toml"))?,
        "# repoctl generates this file.\na = 1\n"
    );
    assert_eq!(drift(dir.path()).len(), 0);
    Ok(())
}

#[test]
fn write_fails_in_a_missing_directory() {
    assert!(
        write(
            Path::new("/nonexistent-repoctl-dir"),
            &selection(&TOOL),
            &rendered(&TOOL),
            &[]
        )
        .is_err()
    );
}

#[test]
fn a_tool_without_a_config_has_no_drift_and_no_file() -> TestResult {
    let dir = tempfile::tempdir()?;
    let tool = Tool {
        config: None,
        ..TOOL
    };
    assert_eq!(
        check_drift(dir.path(), &selection(&tool), &rendered(&tool), &[]).len(),
        0
    );
    write(dir.path(), &selection(&tool), &rendered(&tool), &[]).map_err(|e| e.to_string())?;
    assert_eq!(fs::read_dir(dir.path())?.count(), 0);
    Ok(())
}

#[test]
fn the_generated_file_is_not_another_config() -> TestResult {
    let dir = tempfile::tempdir()?;
    assert_eq!(others(dir.path(), &["demo.toml"]).len(), 0);
    Ok(())
}

#[test]
fn a_nested_file_with_the_name_is_another_config() -> TestResult {
    let dir = tempfile::tempdir()?;
    let problems = others(dir.path(), &["sub/demo.toml", ".demo.toml", "a.py"]);
    assert_eq!(problems.len(), 2);
    assert!(problems[0].contains("sub"));
    assert!(problems[1].starts_with(".demo.toml"));
    Ok(())
}

#[test]
fn a_toml_table_in_a_file_is_another_config() -> TestResult {
    let dir = tempfile::tempdir()?;
    fs::write(
        dir.path().join("pyproject.toml"),
        "[tool.demo.lint]\nx = 1\n",
    )?;
    let problems = others(dir.path(), &["pyproject.toml"]);
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("`tool.demo`"));
    Ok(())
}

#[test]
fn a_file_without_the_table_is_not_another_config() -> TestResult {
    let dir = tempfile::tempdir()?;
    fs::write(
        dir.path().join("pyproject.toml"),
        "[tool.other]\nx = 1\n[tool]\ndemo = 1\n",
    )?;
    assert_eq!(others(dir.path(), &["pyproject.toml"]).len(), 0);
    Ok(())
}

#[test]
fn a_file_that_is_not_toml_is_a_problem() -> TestResult {
    let dir = tempfile::tempdir()?;
    fs::write(dir.path().join("pyproject.toml"), "[[")?;
    let problems = others(dir.path(), &["pyproject.toml"]);
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("not valid TOML"));
    Ok(())
}

#[test]
fn a_file_that_cannot_be_read_is_a_problem() -> TestResult {
    let dir = tempfile::tempdir()?;
    let problems = others(dir.path(), &["pyproject.toml"]);
    assert_eq!(problems.len(), 1);
    assert!(problems[0].starts_with("cannot read pyproject.toml"));
    Ok(())
}

#[test]
fn embedded_content_with_crlf_is_written_with_lf_and_is_not_drift() -> TestResult {
    let dir = tempfile::tempdir()?;
    let tool = Tool {
        config: Some(config("# repoctl generates this file.\r\na = 1\r\n")),
        ..TOOL
    };
    write(dir.path(), &selection(&tool), &rendered(&tool), &[]).map_err(|e| e.to_string())?;
    assert_eq!(
        fs::read_to_string(dir.path().join("demo.toml"))?,
        "# repoctl generates this file.\na = 1\n"
    );
    assert_eq!(
        check_drift(dir.path(), &selection(&tool), &rendered(&tool), &[]).len(),
        0
    );
    fs::write(
        dir.path().join("demo.toml"),
        "# repoctl generates this file.\r\na = 1\r\n",
    )?;
    assert_eq!(
        check_drift(dir.path(), &selection(&tool), &rendered(&tool), &[]).len(),
        0
    );
    Ok(())
}

#[test]
fn a_table_of_a_json_file_is_a_config_of_the_tool() -> TestResult {
    let dir = tempfile::tempdir()?;
    fs::write(
        dir.path().join("package.json"),
        "{\"demo\": {\"a\": 1}, \"name\": \"x\"}",
    )?;
    let tool = Tool {
        others: &["package.json:demo", "package.json:demo.b"],
        ..TOOL
    };
    let found = check_others(dir.path(), &selection(&tool), &paths(&["package.json"]));
    assert_eq!(found.len(), 1);
    assert!(
        found[0].contains("package.json has the table `demo`"),
        "{found:?}"
    );
    Ok(())
}

#[test]
fn a_json_file_that_is_not_valid_is_a_problem() -> TestResult {
    let dir = tempfile::tempdir()?;
    fs::write(dir.path().join("package.json"), "{")?;
    let tool = Tool {
        others: &["package.json:demo"],
        ..TOOL
    };
    let found = check_others(dir.path(), &selection(&tool), &paths(&["package.json"]));
    assert!(found[0].contains("is not valid JSON"), "{found:?}");
    Ok(())
}

#[test]
fn a_generated_file_in_each_directory_of_a_directory_tool_is_not_another_file() -> TestResult {
    let tool = Tool {
        scope: Scope::Directory {
            markers: Markers::CargoRoot,
        },
        ..TOOL
    };
    let selections = vec![Selection {
        directories: paths(&["", "sub"]),
        arguments: vec![Vec::new(); 2],
        ..selection(&tool).remove(0)
    }];
    let dir = tempfile::tempdir()?;
    let found = check_others(
        dir.path(),
        &selections,
        &paths(&["demo.toml", "sub/demo.toml", "other/demo.toml"]),
    );
    assert_eq!(found.len(), 1);
    assert!(
        found[0].starts_with("other/demo.toml is a config file"),
        "{found:?}"
    );
    let rendered = rendered(&tool);
    fs::create_dir(dir.path().join("sub"))?;
    write(dir.path(), &selections, &rendered, &[])?;
    assert!(dir.path().join("demo.toml").is_file());
    assert!(dir.path().join("sub").join("demo.toml").is_file());
    assert_eq!(
        check_drift(dir.path(), &selections, &rendered, &[]),
        Vec::<String>::new()
    );
    Ok(())
}
