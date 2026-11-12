use std::fs;
use std::path::PathBuf;

use super::markers::directories;
use crate::tools::Markers;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const WORKSPACE: &str = "[workspace]\nmembers = [\"crates/*\"]\n";
const PACKAGE: &str = "[package]\nname = \"a\"\nversion = \"0.1.0\"\n";

/// Writes the manifests under a temporary root and returns the roots of the Cargo projects.
fn roots(manifests: &[(&str, &str)]) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let mut files = Vec::new();
    for (path, text) in manifests {
        let path = PathBuf::from(path);
        let full = dir.path().join(&path);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(full, text)?;
        files.push(path);
    }
    let found = directories(&Markers::CargoRoot, &files, dir.path()).map_err(|e| e.to_string())?;
    Ok(found
        .iter()
        .map(|directory| directory.display().to_string())
        .collect())
}

#[test]
fn a_workspace_root_is_a_root_and_its_members_are_not() -> TestResult {
    let found = roots(&[
        ("Cargo.toml", WORKSPACE),
        ("crates/a/Cargo.toml", PACKAGE),
        ("crates/b/Cargo.toml", PACKAGE),
    ])?;
    assert_eq!(found, [""]);
    Ok(())
}

#[test]
fn a_package_without_a_workspace_is_a_root() -> TestResult {
    assert_eq!(roots(&[("Cargo.toml", PACKAGE)])?, [""]);
    Ok(())
}

#[test]
fn a_standalone_package_under_a_directory_without_a_manifest_is_a_root() -> TestResult {
    let found = roots(&[
        ("tools/x/Cargo.toml", PACKAGE),
        ("docs/y/Cargo.toml", PACKAGE),
    ])?;
    assert_eq!(found, ["docs/y", "tools/x"]);
    Ok(())
}

#[test]
fn a_workspace_below_a_package_is_a_root_too() -> TestResult {
    let found = roots(&[
        ("Cargo.toml", PACKAGE),
        ("sub/Cargo.toml", WORKSPACE),
        ("sub/crates/a/Cargo.toml", PACKAGE),
    ])?;
    assert_eq!(found, ["", "sub"]);
    Ok(())
}

#[test]
fn a_manifest_that_is_not_valid_toml_is_an_error() -> TestResult {
    let dir = tempfile::tempdir()?;
    fs::write(dir.path().join("Cargo.toml"), "[workspace")?;
    let files = [PathBuf::from("Cargo.toml")];
    let error = directories(&Markers::CargoRoot, &files, dir.path()).err();
    assert!(error.is_some_and(|fatal| fatal.to_string().contains("not valid TOML")));
    Ok(())
}

/// The marker directories for a list of paths. These markers read no file.
fn found(markers: &Markers, names: &[&str]) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let files: Vec<PathBuf> = names.iter().map(PathBuf::from).collect();
    let directories =
        directories(markers, &files, std::path::Path::new(".")).map_err(|e| e.to_string())?;
    Ok(directories
        .iter()
        .map(|directory| directory.display().to_string())
        .collect())
}

#[test]
fn a_package_root_has_no_package_json_in_a_parent_directory() -> TestResult {
    let names = [
        "package.json",
        "packages/a/package.json",
        "tools/package.json",
        "tools/x/src/a.ts",
    ];
    assert_eq!(found(&Markers::PackageRoot, &names)?, [""]);
    Ok(())
}

#[test]
fn packages_without_a_root_package_json_are_separate_roots() -> TestResult {
    let names = [
        "app/package.json",
        "app/inner/package.json",
        "web/package.json",
    ];
    assert_eq!(found(&Markers::PackageRoot, &names)?, ["app", "web"]);
    Ok(())
}

#[test]
fn a_file_name_marker_is_each_directory_with_the_file() -> TestResult {
    let names = [
        "tsconfig.json",
        "app/tsconfig.json",
        "app/src/a.ts",
        "b/tsconfig.base.json",
    ];
    assert_eq!(
        found(&Markers::FileName("tsconfig.json"), &names)?,
        ["", "app"]
    );
    Ok(())
}
