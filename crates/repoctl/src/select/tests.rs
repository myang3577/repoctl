use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::{Config, ConfigPass, Markers, Scope, Source, Tool};

use super::select as select_with;
use crate::error::Result;
use crate::exceptions::{Exceptions, Skip};

type TestResult = std::result::Result<(), Box<dyn std::error::Error>>;

fn select<'a>(tools: &'a [Tool], files: &[PathBuf]) -> Result<Vec<super::Selection<'a>>> {
    select_with(tools, files, files, Path::new("."), &Exceptions::default())
}

const PYTHON: Tool = Tool {
    name: "python",
    source: Source::Managed {
        package: "python-tool",
        version: "1.0.0",
        runtime: &[],
    },
    globs: &["**/*.py", "**/*.pyi"],
    scope: Scope::Files,
    prefix: "",
    check: &[],
    fix: None,
    config: None,
    others: &[],
    rule_keys: &[],
    extension: None,
    project_check: None,
};

const TOML: Tool = Tool {
    name: "toml",
    source: Source::Managed {
        package: "toml-tool",
        version: "1.0.0",
        runtime: &[],
    },
    globs: &["**/*.toml"],
    scope: Scope::Files,
    prefix: "",
    check: &[],
    fix: None,
    config: Some(Config {
        content: "",
        path: "tool.toml",
        pass: ConfigPass::Flag("--config"),
    }),
    others: &[],
    rule_keys: &[],
    extension: None,
    project_check: None,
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
        scope: Scope::Files,
        prefix: "",
        ..PYTHON
    };
    assert!(select(&[tool], &paths(&["a.py"])).is_err());
}

#[test]
fn a_skip_removes_a_path_for_one_tool_only() -> Result<()> {
    let tools = [PYTHON, TOML];
    let exceptions = Exceptions {
        words: Vec::new(),
        licenses: Vec::new(),
        skips: vec![
            Skip {
                tool: "python".to_owned(),
                path: "raw/".to_owned(),
            },
            Skip {
                tool: "python".to_owned(),
                path: "one.py".to_owned(),
            },
        ],
        rules: Vec::new(),
    };
    let files = paths(&["raw/a.py", "raw/sub/b.py", "one.py", "two.py", "raw/c.toml"]);
    let selections = select_with(&tools, &files, &files, Path::new("."), &exceptions)?;
    assert_eq!(selections[0].files, paths(&["two.py"]));
    assert_eq!(selections[1].files, paths(&["raw/c.toml"]));
    let only = paths(&["raw/a.py"]);
    assert!(select_with(&tools, &only, &only, Path::new("."), &exceptions)?.is_empty());
    Ok(())
}

const CARGO: Tool = Tool {
    name: "cargo-tool",
    source: Source::Managed {
        package: "cargo-tool",
        version: "1.0.0",
        runtime: &[],
    },
    globs: &["**/*.rs", "**/Cargo.toml"],
    scope: Scope::Directory {
        markers: Markers::CargoRoot,
    },
    prefix: "",
    check: &[],
    fix: None,
    config: Some(Config {
        content: "",
        path: "cargo-tool.toml",
        pass: ConfigPass::Env("CARGO_TOOL_DIR"),
    }),
    others: &[],
    rule_keys: &[],
    extension: None,
    project_check: None,
};

const WHOLE: Tool = Tool {
    name: "whole",
    scope: Scope::Whole,
    config: None,
    ..PYTHON
};

fn manifests(
    files: &[(&str, &str)],
) -> std::result::Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    for (path, text) in files {
        let full = dir.path().join(path);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(full, text)?;
    }
    Ok(dir)
}

const WORKSPACE: &str = "[workspace]\nmembers = [\"crates/*\"]\n";
const PACKAGE: &str = "[package]\nname = \"a\"\nversion = \"0.1.0\"\n";

#[test]
fn a_directory_tool_runs_in_each_cargo_root_with_its_files() -> TestResult {
    let dir = manifests(&[
        ("Cargo.toml", WORKSPACE),
        ("crates/a/Cargo.toml", PACKAGE),
        ("tools/x/Cargo.toml", PACKAGE),
    ])?;
    let files = paths(&[
        "Cargo.toml",
        "crates/a/Cargo.toml",
        "crates/a/src/lib.rs",
        "tools/x/Cargo.toml",
        "README.md",
    ]);
    let tools = [CARGO];
    let selections = select_with(&tools, &files, &files, dir.path(), &Exceptions::default())?;
    assert_eq!(selections[0].directories, paths(&[""]));
    assert_eq!(selections[0].files.len(), 4);
    assert_eq!(selections[0].config_files(), paths(&["cargo-tool.toml"]));
    Ok(())
}

#[test]
fn staged_files_select_a_directory_tool_through_the_markers_of_the_full_list() -> TestResult {
    let dir = manifests(&[
        ("w/Cargo.toml", WORKSPACE),
        ("w/crates/a/Cargo.toml", PACKAGE),
        ("tools/x/Cargo.toml", PACKAGE),
    ])?;
    let all = paths(&[
        "w/Cargo.toml",
        "w/crates/a/Cargo.toml",
        "w/crates/a/src/lib.rs",
        "tools/x/Cargo.toml",
        "tools/x/src/main.rs",
        "README.md",
    ]);
    let none = Exceptions::default();
    let tools = [CARGO];
    let staged = paths(&["w/crates/a/src/lib.rs", "tools/x/src/main.rs"]);
    let selections = select_with(&tools, &staged, &all, dir.path(), &none)?;
    assert_eq!(selections[0].directories, paths(&["tools/x", "w"]));
    assert_eq!(selections[0].files, staged);
    let only = paths(&["tools/x/src/main.rs"]);
    let selections = select_with(&tools, &only, &all, dir.path(), &none)?;
    assert_eq!(selections[0].directories, paths(&["tools/x"]));
    let docs = paths(&["README.md"]);
    assert!(select_with(&tools, &docs, &all, dir.path(), &none)?.is_empty());
    Ok(())
}

#[test]
fn a_whole_tool_gets_all_its_files_when_one_file_is_staged() -> TestResult {
    let all = paths(&["a.py", "b.py", "c.txt"]);
    let staged = paths(&["b.py"]);
    let tools = [WHOLE];
    let selections = select_with(
        &tools,
        &staged,
        &all,
        Path::new("."),
        &Exceptions::default(),
    )?;
    assert_eq!(selections[0].files, paths(&["a.py", "b.py"]));
    let other = paths(&["c.txt"]);
    assert!(select_with(&tools, &other, &all, Path::new("."), &Exceptions::default())?.is_empty());
    Ok(())
}
