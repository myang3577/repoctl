use std::path::{Path, PathBuf};

use super::{choose, is_main_package};
use crate::select::tests::manifests;
use crate::tools::Layout;
use crate::tools::fixtures::GO_LAYOUTS;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn is_main(text: &str) -> bool {
    is_main_package(text.as_bytes()).unwrap_or(false)
}

#[test]
fn a_plain_package_main_clause_is_main() {
    assert!(is_main("package main\n"));
    assert!(is_main("package   main // the program\n\nfunc main() {}\n"));
}

#[test]
fn comments_and_blank_lines_before_the_clause_are_skipped() {
    assert!(is_main("// Command x.\n\n/* a\n b */ package main\n"));
    assert!(is_main("/* a */ /* b */\npackage main\n"));
    assert!(is_main("//go:build linux\n\npackage main\n"));
}

#[test]
fn another_package_name_is_not_main() {
    assert!(!is_main("package mainx\n"));
    assert!(!is_main("package main_test\n"));
    assert!(!is_main("package greeting\n"));
    assert!(!is_main("packagemain\n"));
}

#[test]
fn a_file_with_no_valid_package_clause_is_not_main() {
    assert!(!is_main(""));
    assert!(!is_main("\n\n// only a comment\n"));
    assert!(!is_main("/* not closed\npackage main\n"));
    assert!(!is_main("import \"fmt\"\npackage main\n"));
    assert!(!is_main("package\n"));
}

#[test]
fn a_go_build_ignore_line_before_the_clause_makes_the_file_not_main() {
    assert!(!is_main("//go:build ignore\n\npackage main\n"));
    assert!(!is_main(
        "// Copyright\n//go:build  ignore\n\npackage main\n"
    ));
    assert!(is_main("package main\n//go:build ignore\n"));
    assert!(is_main("//go:build ignored\n\npackage main\n"));
}

const LAYOUTS: &[Layout] = GO_LAYOUTS;

fn chosen(
    files: &[(&str, &str)],
    root: &Path,
) -> Result<Option<&'static [&'static str]>, Box<dyn std::error::Error>> {
    let paths: Vec<PathBuf> = files.iter().map(|(path, _)| PathBuf::from(path)).collect();
    let refs: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    Ok(choose(LAYOUTS, Path::new(""), &refs, root).map_err(|error| error.to_string())?)
}

#[test]
fn the_first_matching_rule_gives_the_arguments() -> TestResult {
    let files = [
        ("main.go", "package main\n"),
        ("a_test.go", "package main\n"),
    ];
    let dir = manifests(&files)?;
    assert_eq!(chosen(&files, dir.path())?, Some(&["./..."][..]));
    let tests = [("lib.go", "package lib\n"), ("a_test.go", "package lib\n")];
    let dir = manifests(&tests)?;
    assert_eq!(chosen(&tests, dir.path())?, Some(&["-test", "./..."][..]));
    Ok(())
}

#[test]
fn a_module_with_no_matching_rule_has_no_arguments() -> TestResult {
    let files = [("lib.go", "package lib\n"), ("go.mod", "module x\n")];
    let dir = manifests(&files)?;
    assert_eq!(chosen(&files, dir.path())?, None);
    Ok(())
}

#[test]
fn files_that_the_go_tool_ignores_do_not_count() -> TestResult {
    let files = [
        ("testdata/main.go", "package main\n"),
        ("vendor/x/main.go", "package main\n"),
        (".hidden/main.go", "package main\n"),
        ("_old/a_test.go", "package old\n"),
        ("ignored.go", "//go:build ignore\n\npackage main\n"),
        ("sub/testdata/a_test.go", "package a\n"),
    ];
    let dir = manifests(&files)?;
    assert_eq!(chosen(&files, dir.path())?, None);
    Ok(())
}

#[test]
fn a_file_below_the_directory_is_judged_by_its_path_from_the_directory() -> TestResult {
    let files = [("vendor/mod/cmd/main.go", "package main\n")];
    let dir = manifests(&files)?;
    let paths = [PathBuf::from("vendor/mod/cmd/main.go")];
    let refs: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    let found = choose(LAYOUTS, Path::new("vendor/mod"), &refs, dir.path())
        .map_err(|error| error.to_string())?;
    assert_eq!(found, Some(&["./..."][..]));
    Ok(())
}

#[test]
fn a_file_that_cannot_be_read_is_an_error_with_its_path() {
    let paths = [PathBuf::from("missing.go")];
    let refs: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    let error = choose(
        LAYOUTS,
        Path::new(""),
        &refs,
        Path::new("/nonexistent-root"),
    )
    .err()
    .map(|fatal| fatal.to_string())
    .unwrap_or_default();
    assert!(
        error.contains("cannot read /nonexistent-root/missing.go"),
        "{error}"
    );
}

#[test]
fn no_layouts_give_empty_arguments() -> TestResult {
    let found =
        choose(&[], Path::new(""), &[], Path::new(".")).map_err(|error| error.to_string())?;
    assert_eq!(found, Some(&[][..]));
    Ok(())
}

#[test]
fn utf8_bom_and_legacy_plus_build_ignore_are_handled() {
    assert!(is_main("\u{feff}package main\n"));
    assert!(!is_main("// +build ignore\n\npackage main\n"));
}
