use std::collections::BTreeSet;

use serde_json::Value;

use super::profiles::{apply, dependencies};
use super::render_json::parse;
use super::render_json_tests::embedded;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const READONLY: &str = "typescript/prefer-readonly-parameter-types";

fn with(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn rules_of(text: &str) -> Result<Value, Box<dyn std::error::Error>> {
    Ok(parse(text)?["rules"].clone())
}

/// The `name` lists of the `allow` entries of the readonly rule, with the package of each.
type Allowed = Vec<(String, Vec<String>)>;

fn allowed(text: &str) -> Result<Allowed, Box<dyn std::error::Error>> {
    let rules = rules_of(text)?;
    let entries = rules[READONLY][1]["allow"]
        .as_array()
        .ok_or("no allow list")?;
    Ok(entries
        .iter()
        .filter(|entry| entry["from"] == "package")
        .map(|entry| {
            let names = entry["name"].as_array().into_iter().flatten();
            (
                entry["package"].as_str().unwrap_or_default().to_owned(),
                names.filter_map(Value::as_str).map(str::to_owned).collect(),
            )
        })
        .collect())
}

#[test]
fn no_dependency_gives_the_embedded_content() -> TestResult {
    assert_eq!(apply(embedded(), &BTreeSet::new())?, embedded());
    assert_eq!(apply(embedded(), &with(&["left-pad"]))?, embedded());
    Ok(())
}

#[test]
fn the_base_has_no_library_entries() -> TestResult {
    let packages: Vec<String> = allowed(embedded())?
        .into_iter()
        .map(|(package, _)| package)
        .collect();
    assert_eq!(packages, ["react"]);
    let rules = rules_of(embedded())?;
    assert!(rules.get("typescript/only-throw-error").is_none());
    assert_eq!(
        rules["eslint/id-length"][1]["exceptions"],
        serde_json::json!(["x", "y"])
    );
    Ok(())
}

#[test]
fn a_dependency_adds_the_entries_of_its_profile() -> TestResult {
    let text = apply(embedded(), &with(&["three"]))?;
    let list = allowed(&text)?;
    assert_eq!(
        list.last(),
        Some(&("three".to_owned(), vec!["AnimationAction".to_owned()]))
    );
    assert!(
        text.contains("// DOM APIs require writable handles."),
        "{text}"
    );
    Ok(())
}

#[test]
fn a_profile_replaces_a_severity_and_adds_options() -> TestResult {
    let text = apply(embedded(), &with(&["@react-three/fiber"]))?;
    assert_eq!(
        rules_of(&text)?["react/no-unknown-property"],
        serde_json::json!(["error", { "ignore": ["intensity", "position", "object"] }])
    );
    Ok(())
}

#[test]
fn a_profile_adds_a_rule_that_the_base_does_not_have() -> TestResult {
    let text = apply(embedded(), &with(&["@tanstack/react-router"]))?;
    let rule = &rules_of(&text)?["typescript/only-throw-error"];
    assert_eq!(rule[0], "error");
    assert_eq!(rule[1]["allow"][0]["name"], "Redirect");
    Ok(())
}

#[test]
fn profiles_append_to_one_list_in_file_order() -> TestResult {
    let text = apply(embedded(), &with(&["three", "constructs", "aws-cdk-lib"]))?;
    let packages: Vec<String> = allowed(&text)?
        .into_iter()
        .map(|(package, _)| package)
        .collect();
    assert_eq!(packages, ["react", "aws-cdk-lib", "constructs", "three"]);
    Ok(())
}

#[test]
fn the_order_of_the_dependency_set_does_not_change_the_result() -> TestResult {
    let first = apply(embedded(), &with(&["three", "motion", "typescript"]))?;
    let second = apply(embedded(), &with(&["typescript", "three", "motion"]))?;
    assert_eq!(first, second);
    Ok(())
}

#[test]
fn two_profiles_append_to_the_id_length_exceptions() -> TestResult {
    let text = apply(embedded(), &with(&["framer-motion", "motion"]))?;
    assert_eq!(
        rules_of(&text)?["eslint/id-length"][1]["exceptions"],
        serde_json::json!(["x", "y", "m", "m"])
    );
    Ok(())
}

#[test]
fn dependencies_come_from_each_section_of_each_package_json() -> TestResult {
    let dir = tempfile::tempdir()?;
    std::fs::create_dir(dir.path().join("app"))?;
    std::fs::write(
        dir.path().join("package.json"),
        r#"{ "dependencies": { "a": "1" }, "devDependencies": { "b": "1" } }"#,
    )?;
    std::fs::write(
        dir.path().join("app/package.json"),
        r#"{ "peerDependencies": { "c": "1" }, "optionalDependencies": { "d": "1" } }"#,
    )?;
    std::fs::write(
        dir.path().join("other.json"),
        r#"{ "dependencies": { "e": "1" } }"#,
    )?;
    let files = ["package.json", "app/package.json", "other.json"].map(Into::into);
    assert_eq!(
        dependencies(dir.path(), &files),
        with(&["a", "b", "c", "d"])
    );
    Ok(())
}

#[test]
fn an_invalid_package_json_has_no_dependencies() -> TestResult {
    let dir = tempfile::tempdir()?;
    std::fs::write(dir.path().join("package.json"), "{")?;
    assert!(dependencies(dir.path(), &["package.json".into()]).is_empty());
    Ok(())
}

#[test]
fn each_profile_names_a_package_and_a_reason() -> TestResult {
    let profiles = parse(include_str!("../tools/configs/oxlint.profiles.json"))?;
    let entries = profiles.as_array().ok_or("not an array")?;
    for entry in entries {
        assert!(
            entry["package"]
                .as_str()
                .is_some_and(|name| !name.is_empty())
        );
        assert!(
            entry["reason"]
                .as_str()
                .is_some_and(|reason| !reason.is_empty())
        );
    }
    Ok(())
}

#[test]
fn a_profile_appends_its_overrides_after_the_base_overrides() -> TestResult {
    let text = apply(embedded(), &with(&["next", "drizzle-orm"]))?;
    let overrides = parse(&text)?["overrides"]
        .as_array()
        .ok_or("no overrides")?
        .clone();
    let base = parse(embedded())?["overrides"]
        .as_array()
        .ok_or("no overrides")?
        .clone();
    assert_eq!(overrides[..base.len()], base[..]);
    let added: Vec<&Value> = overrides[base.len()..].iter().collect();
    assert_eq!(added.len(), 4);
    assert_eq!(added[0]["rules"]["import/no-default-export"], "off");
    assert_eq!(
        added[1]["rules"]["react/only-export-components"][0],
        "error"
    );
    assert_eq!(added[2]["rules"]["import/group-exports"], "off");
    assert_eq!(added[3]["rules"]["unicorn/no-thenable"], "off");
    assert_eq!(rules_of(&text)?["unicorn/no-null"], "off");
    Ok(())
}

#[test]
fn a_profile_without_overrides_leaves_the_overrides_unchanged() -> TestResult {
    let text = apply(embedded(), &with(&["three"]))?;
    assert_eq!(parse(&text)?["overrides"], parse(embedded())?["overrides"]);
    Ok(())
}

#[test]
fn a_bare_side_effect_import_is_allowed_for_server_only_and_client_only() -> TestResult {
    let text = apply(embedded(), &with(&["server-only", "client-only"]))?;
    let allow = &rules_of(&text)?["import/no-unassigned-import"][1]["allow"];
    assert_eq!(allow[3], "server-only");
    assert_eq!(allow[4], "client-only");
    Ok(())
}

#[test]
fn the_library_profiles_allow_their_own_types_only() -> TestResult {
    let text = apply(
        embedded(),
        &with(&["drizzle-orm", "postgres", "next", "react", "motion"]),
    )?;
    let packages: Vec<String> = allowed(&text)?
        .into_iter()
        .map(|(package, _)| package)
        .collect();
    assert_eq!(
        packages,
        [
            "react",
            "motion-dom",
            "next",
            "postgres",
            "drizzle-orm",
            "react"
        ]
    );
    Ok(())
}
