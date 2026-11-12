use std::path::PathBuf;

use crate::tools::{Config, Source, Tool};

use super::select;

const PYTHON: Tool = Tool {
    name: "python",
    source: Source::Managed {
        package: "python-tool",
        version: "1.0.0",
    },
    globs: &["**/*.py", "**/*.pyi"],
    check: &[],
    fix: None,
    config: None,
    others: &[],
};

const TOML: Tool = Tool {
    name: "toml",
    source: Source::Managed {
        package: "toml-tool",
        version: "1.0.0",
    },
    globs: &["**/*.toml"],
    check: &[],
    fix: None,
    config: Some(Config {
        content: "",
        path: "tool.toml",
        flag: "--config",
    }),
    others: &[],
};

fn paths(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(PathBuf::from).collect()
}

#[test]
fn a_glob_matches_the_root_and_nested_directories() {
    let files = paths(&["a.py", "pkg/b.py", "pkg/deep/c.pyi", "d.txt"]);
    let tools = [PYTHON];
    let selections = select(&tools, &files).map_err(|e| e.to_string());
    let selections = selections.unwrap_or_default();
    assert_eq!(selections.len(), 1);
    assert_eq!(
        selections[0].files,
        paths(&["a.py", "pkg/b.py", "pkg/deep/c.pyi"])
    );
    assert_eq!(selections[0].matched, ["**/*.py", "**/*.pyi"]);
}

#[test]
fn a_tool_without_a_matching_file_is_not_selected() {
    let tools = [PYTHON, TOML];
    let selections = select(&tools, &paths(&["a.txt"])).unwrap_or_default();
    assert_eq!(selections.len(), 0);
}

#[test]
fn matched_lists_only_globs_that_matched() {
    let tools = [PYTHON];
    let selections = select(&tools, &paths(&["a.py"])).unwrap_or_default();
    assert_eq!(selections[0].matched, ["**/*.py"]);
}

#[test]
fn the_order_of_the_table_is_kept() {
    let tools = [TOML, PYTHON];
    let selections = select(&tools, &paths(&["a.py", "b.toml"])).unwrap_or_default();
    let names: Vec<&str> = selections.iter().map(|s| s.tool.name).collect();
    assert_eq!(names, ["toml", "python"]);
}

#[test]
fn a_generated_file_does_not_select_its_tool() {
    let tools = [TOML];
    let selections = select(&tools, &paths(&["tool.toml"])).unwrap_or_default();
    assert_eq!(selections.len(), 0);
}

#[test]
fn a_generated_file_is_not_given_to_a_selected_tool() {
    let tools = [TOML];
    let selections =
        select(&tools, &paths(&["tool.toml", "sub/tool.toml", "x.toml"])).unwrap_or_default();
    assert_eq!(selections[0].files, paths(&["sub/tool.toml", "x.toml"]));
}

#[test]
fn an_invalid_glob_is_an_error() {
    let tool = Tool {
        globs: &["[a"],
        ..PYTHON
    };
    assert!(select(&[tool], &paths(&["a.py"])).is_err());
}
