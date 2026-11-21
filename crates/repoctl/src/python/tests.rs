use std::fs;
use std::path::PathBuf;

use super::{Project, Settings, lowest_minor, projects, settings};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn project(directory: &str, minor: Option<u64>) -> Project {
    Project {
        directory: directory.to_owned(),
        minor,
    }
}

fn owned(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn pairs(entries: &[(&str, &str)]) -> Vec<(String, String)> {
    entries
        .iter()
        .map(|(glob, version)| ((*glob).to_owned(), (*version).to_owned()))
        .collect()
}

/// Each case is the result of ruff 0.17.4 for a `pyproject.toml` next to its config file.
#[test]
fn the_lowest_version_is_the_one_that_ruff_finds() {
    let cases = [
        (">=3.15", Some(15)),
        (">=3.9,<4", Some(9)),
        ("~=3.11", Some(11)),
        ("==3.12.*", Some(12)),
        (">3.10", Some(10)),
        ("~=3.11.2", Some(11)),
        ("==3.8", Some(8)),
        (">= 3.10 , != 3.11.*", Some(10)),
        ("===3.13", Some(13)),
        (">=3.12.0rc1", Some(12)),
        ("<4,>=3.14", Some(14)),
        ("!=3.9.*,>=3.8", Some(8)),
        ("<3.13,>3.9,>=3.11", Some(9)),
        ("<3.13", None),
        (">=3", None),
        (">=3.6", None),
        (">=3.20", None),
        (">=2.7", None),
        ("", None),
    ];
    for (specifiers, expected) in cases {
        assert_eq!(lowest_minor(specifiers), expected, "{specifiers}");
    }
}

#[test]
fn each_pyproject_file_is_a_project_in_directory_order() -> TestResult {
    let dir = tempfile::tempdir()?;
    fs::create_dir_all(dir.path().join("tools/gen"))?;
    fs::create_dir_all(dir.path().join("python"))?;
    fs::write(
        dir.path().join("tools/gen/pyproject.toml"),
        "[project]\nrequires-python = \">=3.12\"\n",
    )?;
    fs::write(
        dir.path().join("python/pyproject.toml"),
        "[project]\nrequires-python = \">=3.15\"\n",
    )?;
    fs::write(dir.path().join("pyproject.toml"), "[tool.demo]\na = 1\n")?;
    let files: Vec<PathBuf> = [
        "tools/gen/pyproject.toml",
        "python/pyproject.toml",
        "python/src/a.py",
        "pyproject.toml",
        "missing/pyproject.toml",
    ]
    .iter()
    .map(PathBuf::from)
    .collect();
    assert_eq!(
        projects(dir.path(), &files),
        [
            project("", None),
            project("missing", None),
            project("python", Some(15)),
            project("tools/gen", Some(12)),
        ]
    );
    Ok(())
}

#[test]
fn a_file_that_is_not_toml_has_no_version() -> TestResult {
    let dir = tempfile::tempdir()?;
    fs::write(dir.path().join("pyproject.toml"), "not toml")?;
    let found = projects(dir.path(), &[PathBuf::from("pyproject.toml")]);
    assert_eq!(found, [project("", None)]);
    Ok(())
}

#[test]
fn no_project_gives_no_settings() -> TestResult {
    let found = settings(&[])?;
    assert_eq!(found, Settings::default());
    assert!(found.is_empty());
    Ok(())
}

#[test]
fn one_project_in_a_directory_gives_its_paths_and_its_version() -> TestResult {
    let found = settings(&[project("python", Some(15))])?;
    assert_eq!(found.src, owned(&["python", "python/src"]));
    assert_eq!(found.target.as_deref(), Some("py315"));
    assert_eq!(found.per_file, []);
    Ok(())
}

#[test]
fn a_root_project_gives_the_default_paths_of_ruff() -> TestResult {
    let found = settings(&[project("", Some(12))])?;
    assert_eq!(found.src, owned(&[".", "src"]));
    assert_eq!(found.target.as_deref(), Some("py312"));
    Ok(())
}

#[test]
fn a_project_with_no_version_gives_its_paths_only() -> TestResult {
    let found = settings(&[project("a", None)])?;
    assert_eq!(found.src, owned(&["a", "a/src"]));
    assert_eq!(found.target, None);
    assert!(!found.is_empty());
    Ok(())
}

#[test]
fn projects_with_one_version_share_the_target_version() -> TestResult {
    let found = settings(&[
        project("a", Some(12)),
        project("b", None),
        project("c", Some(12)),
    ])?;
    assert_eq!(found.target.as_deref(), Some("py312"));
    assert_eq!(found.per_file, []);
    Ok(())
}

#[test]
fn different_versions_with_no_root_project_are_per_file_only() -> TestResult {
    let found = settings(&[project("a", Some(12)), project("b", Some(15))])?;
    assert_eq!(found.target, None);
    assert_eq!(
        found.per_file,
        pairs(&[("a/**", "py312"), ("b/**", "py315")])
    );
    Ok(())
}

#[test]
fn the_root_version_is_the_target_and_a_different_project_is_per_file() -> TestResult {
    let found = settings(&[
        project("", Some(10)),
        project("a", Some(10)),
        project("b", Some(15)),
    ])?;
    assert_eq!(found.target.as_deref(), Some("py310"));
    assert_eq!(found.per_file, pairs(&[("b/**", "py315")]));
    Ok(())
}

#[test]
fn an_inner_project_with_the_version_of_its_outer_project_has_no_entry() -> TestResult {
    let found = settings(&[
        project("a", Some(12)),
        project("a/b", Some(12)),
        project("ab", Some(15)),
    ])?;
    assert_eq!(
        found.per_file,
        pairs(&[("a/**", "py312"), ("ab/**", "py315")])
    );
    Ok(())
}

#[test]
fn an_inner_project_below_an_outer_project_with_no_entry_gets_an_entry() -> TestResult {
    let found = settings(&[
        project("", Some(12)),
        project("a", Some(12)),
        project("a/b", Some(15)),
    ])?;
    assert_eq!(found.target.as_deref(), Some("py312"));
    assert_eq!(found.per_file, pairs(&[("a/b/**", "py315")]));
    Ok(())
}

#[test]
fn an_inner_project_with_a_different_version_than_an_outer_entry_is_an_error() {
    let message = settings(&[
        project("a", Some(12)),
        project("a/b", Some(9)),
        project("c", Some(15)),
    ])
    .map_or_else(|fatal| fatal.to_string(), |_| String::new());
    assert!(
        message.contains("a/b/pyproject.toml requires Python 3.9"),
        "{message}"
    );
    assert!(
        message.contains("a/pyproject.toml requires Python 3.12"),
        "{message}"
    );
}
