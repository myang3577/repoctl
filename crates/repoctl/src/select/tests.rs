use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::fixtures::{BASE, GO_LAYOUTS, MANAGED_SOURCE};
use crate::tools::{Config, ConfigPass, Markers, Scope, TOOLS, Tool};

use super::select as select_with;
use crate::error::Result;
use crate::exceptions::{Allow, Exceptions, Skip};

type TestResult = std::result::Result<(), Box<dyn std::error::Error>>;

fn select<'a>(tools: &'a [Tool], files: &[PathBuf]) -> Result<Vec<super::Selection<'a>>> {
    select_with(tools, files, files, Path::new("."), &Exceptions::default())
}

const PYTHON: Tool = Tool {
    name: "python",
    source: MANAGED_SOURCE,
    globs: &["**/*.py", "**/*.pyi"],
    ..BASE
};

const TOML: Tool = Tool {
    name: "toml",
    source: MANAGED_SOURCE,
    globs: &["**/*.toml"],
    config: Some(Config {
        content: "",
        path: "tool.toml",
        pass: ConfigPass::Flag("--config"),
    }),
    ..BASE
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
fn the_generated_file_of_a_directory_tool_is_not_matched_in_any_directory() {
    const IN_DIRECTORY: Tool = Tool {
        name: "in-directory",
        scope: Scope::Directory {
            markers: Markers::FileName("marker"),
        },
        config: Some(Config {
            content: "",
            path: "tool.toml",
            pass: ConfigPass::Flag("--config"),
        }),
        ..BASE
    };
    let tools = [IN_DIRECTORY, TOML];
    let selections = select(&tools, &paths(&["app/tool.toml", "app/x.toml"])).unwrap_or_default();
    assert_eq!(selections.len(), 1);
    assert_eq!(selections[0].files, paths(&["app/x.toml"]));
}

#[test]
fn an_excluded_file_does_not_select_its_tool_and_is_not_given_to_it() {
    const YAML: Tool = Tool {
        name: "yaml",
        source: MANAGED_SOURCE,
        globs: &["**/*.yaml"],
        excludes: &["**/pnpm-lock.yaml"],
        ..BASE
    };
    let tools = [YAML];
    assert!(
        select(&tools, &paths(&["pnpm-lock.yaml"]))
            .unwrap_or_default()
            .is_empty()
    );
    let selections = select(&tools, &paths(&["a/pnpm-lock.yaml", "a.yaml"])).unwrap_or_default();
    assert_eq!(selections[0].files, paths(&["a.yaml"]));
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
        ..Exceptions::default()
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
    source: MANAGED_SOURCE,
    globs: &["**/*.rs", "**/Cargo.toml"],
    scope: Scope::Directory {
        markers: Markers::CargoRoot,
    },
    config: Some(Config {
        content: "",
        path: "cargo-tool.toml",
        pass: ConfigPass::Env("CARGO_TOOL_DIR"),
    }),
    ..BASE
};

const WHOLE: Tool = Tool {
    name: "whole",
    scope: Scope::Whole,
    config: None,
    ..PYTHON
};

pub(super) fn manifests(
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

#[test]
fn osv_scanner_is_a_whole_tool_and_a_staged_lock_file_selects_all_lock_files() -> TestResult {
    let osv = TOOLS.iter().find(|tool| tool.name == "osv-scanner");
    let tool = osv.map(std::slice::from_ref).unwrap_or_default();
    assert!(matches!(tool[0].scope, Scope::Whole));
    let all = paths(&[
        "Cargo.lock",
        "uv.lock",
        "web/package-lock.json",
        "go.mod",
        "src/lib.rs",
    ]);
    let staged = paths(&["uv.lock"]);
    let none = Exceptions::default();
    let selections = select_with(tool, &staged, &all, Path::new("."), &none)?;
    assert_eq!(
        selections[0].files,
        paths(&["uv.lock", "web/package-lock.json", "go.mod"])
    );
    let source = paths(&["Cargo.lock", "src/lib.rs"]);
    assert!(select_with(tool, &source, &all, Path::new("."), &none)?.is_empty());
    Ok(())
}

const GO_LAYOUT: Tool = Tool {
    name: "go-layout",
    source: MANAGED_SOURCE,
    globs: &["**/*.go", "**/go.mod"],
    scope: Scope::Directory {
        markers: Markers::FileName("go.mod"),
    },
    layouts: GO_LAYOUTS,
    ..BASE
};

const MODULE: &str = "module x\n";

#[test]
fn a_layout_chooses_the_arguments_of_each_module() -> TestResult {
    let dir = manifests(&[
        ("app/go.mod", MODULE),
        ("app/main.go", "package main\n"),
        ("lib/go.mod", MODULE),
        ("lib/lib.go", "package lib\n"),
        ("lib/lib_test.go", "package lib\n"),
    ])?;
    let all = paths(&[
        "app/go.mod",
        "app/main.go",
        "lib/go.mod",
        "lib/lib.go",
        "lib/lib_test.go",
    ]);
    let tools = [GO_LAYOUT];
    let selections = select_with(&tools, &all, &all, dir.path(), &Exceptions::default())?;
    assert_eq!(selections[0].directories, paths(&["app", "lib"]));
    assert_eq!(
        selections[0].arguments,
        [&["./..."][..], &["-test", "./..."][..]]
    );
    Ok(())
}

#[test]
fn a_module_with_no_matching_layout_is_dropped_with_its_files() -> TestResult {
    let dir = manifests(&[
        ("app/go.mod", MODULE),
        ("app/main.go", "package main\n"),
        ("lib/go.mod", MODULE),
        ("lib/lib.go", "package lib\n"),
    ])?;
    let all = paths(&["app/go.mod", "app/main.go", "lib/go.mod", "lib/lib.go"]);
    let tools = [GO_LAYOUT];
    let none = Exceptions::default();
    let selections = select_with(&tools, &all, &all, dir.path(), &none)?;
    assert_eq!(selections[0].directories, paths(&["app"]));
    assert_eq!(selections[0].arguments.len(), 1);
    assert_eq!(selections[0].files, paths(&["app/go.mod", "app/main.go"]));
    let library = paths(&["lib/go.mod", "lib/lib.go"]);
    assert!(select_with(&tools, &library, &all, dir.path(), &none)?.is_empty());
    Ok(())
}

#[test]
fn a_nested_module_has_its_own_layout() -> TestResult {
    let dir = manifests(&[
        ("go.mod", MODULE),
        ("main.go", "package main\n"),
        ("inner/go.mod", MODULE),
        ("inner/inner.go", "package inner\n"),
    ])?;
    let all = paths(&["go.mod", "main.go", "inner/go.mod", "inner/inner.go"]);
    let tools = [GO_LAYOUT];
    let selections = select_with(&tools, &all, &all, dir.path(), &Exceptions::default())?;
    assert_eq!(selections[0].directories, paths(&[""]));
    assert_eq!(selections[0].arguments, [&["./..."][..]]);
    Ok(())
}

#[test]
fn with_staged_the_layout_comes_from_all_files_of_the_module() -> TestResult {
    let dir = manifests(&[
        ("go.mod", MODULE),
        ("lib.go", "package lib\n"),
        ("lib_test.go", "package lib\n"),
    ])?;
    let all = paths(&["go.mod", "lib.go", "lib_test.go"]);
    let staged = paths(&["lib.go"]);
    let tools = [GO_LAYOUT];
    let none = Exceptions::default();
    let selections = select_with(&tools, &staged, &all, dir.path(), &none)?;
    assert_eq!(selections[0].arguments, [&["-test", "./..."][..]]);
    assert_eq!(selections[0].files, staged);
    Ok(())
}

#[test]
fn deptry_gets_the_packages_of_the_allow_entries_of_each_project() -> TestResult {
    let allow = |path: &str, package: &str| Allow {
        tool: "deptry".to_owned(),
        rule: "DEP002".to_owned(),
        path: path.to_owned(),
        package: Some(package.to_owned()),
    };
    let exceptions = Exceptions {
        allows: vec![allow("python/pyproject.toml", "tensorboard")],
        ..Exceptions::default()
    };
    let all = paths(&[
        "python/pyproject.toml",
        "python/a.py",
        "tools/pyproject.toml",
        "tools/b.py",
    ]);
    let selections = select_with(TOOLS, &all, &all, Path::new("."), &exceptions)?;
    let deptry = selections.iter().find(|found| found.tool.name == "deptry");
    let (directories, arguments) = deptry
        .map(|found| (found.directories.clone(), found.arguments.clone()))
        .unwrap_or_default();
    assert_eq!(directories, paths(&["python", "tools"]));
    assert_eq!(
        arguments,
        [vec!["--per-rule-ignores", "DEP002=tensorboard"], Vec::new()]
    );
    let ty = selections.iter().find(|found| found.tool.name == "ty");
    assert!(ty.is_some_and(|found| found.arguments.iter().all(Vec::is_empty)));
    Ok(())
}
