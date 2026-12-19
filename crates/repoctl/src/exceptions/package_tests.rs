//! `allow` entries that name a package, for deptry.

use std::path::{Path, PathBuf};

use super::{Allow, Exceptions, parse::parse, validate};
use crate::tools::TOOLS;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const ENTRY: &str = "[[allow]]\ntool = \"deptry\"\nrule = \"DEP002\"\npath = \
                     \"python/pyproject.toml\"\npackage = \"tensorboard\"\nreason = \"torch \
                     imports it at run time\"\n";

fn allow(rule: &str, path: &str, package: Option<&str>) -> Allow {
    Allow {
        tool: "deptry".to_owned(),
        rule: rule.to_owned(),
        path: path.to_owned(),
        package: package.map(str::to_owned),
    }
}

fn exceptions(allows: Vec<Allow>) -> Exceptions {
    Exceptions {
        allows,
        ..Exceptions::default()
    }
}

/// The problems of the entries in a repository with two projects.
fn problems(allows: Vec<Allow>) -> String {
    let files: Vec<PathBuf> = ["python/pyproject.toml", "pyproject.toml", "python/a.py"]
        .iter()
        .map(PathBuf::from)
        .collect();
    validate(&exceptions(allows), TOOLS, &files, &files)
        .err()
        .map(|fatal| fatal.to_string())
        .unwrap_or_default()
}

#[test]
fn an_allow_with_a_package_is_read() -> TestResult {
    let parsed = parse(ENTRY).map_err(|fatal| fatal.to_string())?;
    let expected = allow("DEP002", "python/pyproject.toml", Some("tensorboard"));
    assert_eq!(parsed.allows, [expected]);
    Ok(())
}

#[test]
fn a_package_must_be_a_string_that_is_not_empty() {
    for (value, message) in [
        ("1", "`package` must be a string"),
        ("\" \"", "`package` must not be empty"),
    ] {
        let text = ENTRY.replace("\"tensorboard\"", value);
        let found = parse(&text).map_or_else(|fatal| fatal.to_string(), |_| String::new());
        assert!(found.contains(message), "{found}");
    }
}

#[test]
fn a_valid_deptry_allow_has_no_problem() {
    let nested = allow("DEP002", "python/pyproject.toml", Some("tensorboard"));
    let root = allow("DEP001", "pyproject.toml", Some("tensorboard"));
    assert_eq!(problems(vec![nested, root]), "");
}

#[test]
fn a_deptry_allow_needs_a_rule_of_deptry_a_manifest_and_one_package() {
    let cases = [
        (
            allow("E501", "python/pyproject.toml", Some("a")),
            "unknown rule. The rules of deptry: DEP001, DEP002, DEP003, DEP004, DEP005",
        ),
        (
            allow("DEP002", "python/a.py", Some("a")),
            "`path` must be the `pyproject.toml` of the project",
        ),
        (
            allow("DEP002", "python/", Some("a")),
            "`path` must be the `pyproject.toml` of the project",
        ),
        (
            allow("DEP002", "python/pyproject.toml", None),
            "missing key `package`",
        ),
        (
            allow("DEP002", "python/pyproject.toml", Some("a|b")),
            "`package` must be one package name",
        ),
        (
            allow("DEP002", "python/pyproject.toml", Some("a,DEP001=b")),
            "`package` must be one package name",
        ),
        (
            allow("DEP002", "other/pyproject.toml", Some("a")),
            "no file matches",
        ),
    ];
    for (entry, message) in cases {
        let found = problems(vec![entry]);
        assert!(found.contains(message), "{message}: {found}");
    }
}

#[test]
fn the_message_of_a_deptry_allow_names_the_package() {
    let found = problems(vec![allow("E501", "python/pyproject.toml", Some("numpy"))]);
    assert!(
        found.contains("[[allow]] deptry E501 python/pyproject.toml numpy: unknown rule"),
        "{found}"
    );
}

#[test]
fn the_same_package_two_times_is_an_error_and_two_packages_are_not() {
    let entry = |package| allow("DEP002", "python/pyproject.toml", Some(package));
    let found = problems(vec![entry("a"), entry("a")]);
    assert!(found.contains("the entry is there two times"), "{found}");
    assert_eq!(problems(vec![entry("a"), entry("b")]), "");
}

#[test]
fn a_package_for_oxlint_is_an_error() {
    let entry = Allow {
        tool: "oxlint".to_owned(),
        ..allow("eslint/no-console", "python/a.py", Some("a"))
    };
    let found = problems(vec![entry]);
    assert!(found.contains("`package` is for deptry only"), "{found}");
}

#[test]
fn the_arguments_of_a_project_have_its_packages_by_rule() {
    let found = exceptions(vec![
        allow("DEP002", "python/pyproject.toml", Some("a")),
        allow("DEP001", "python/pyproject.toml", Some("b")),
        allow("DEP002", "python/pyproject.toml", Some("c")),
        allow("DEP002", "pyproject.toml", Some("d")),
    ]);
    assert_eq!(
        found.package_arguments("deptry", Path::new("python")),
        ["--per-rule-ignores", "DEP002=a|c,DEP001=b"]
    );
    assert_eq!(
        found.package_arguments("deptry", Path::new("")),
        ["--per-rule-ignores", "DEP002=d"]
    );
    assert_eq!(
        found.package_arguments("deptry", Path::new("other")),
        Vec::<String>::new()
    );
    assert_eq!(
        found.package_arguments("oxlint", Path::new("python")),
        Vec::<String>::new()
    );
}
