use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use serde_json::json;

use super::{render, scope};
use crate::config::render_json::parse;
use crate::config::render_tests::rule_of;
use crate::config::{check_drift, render_all, write};
use crate::exceptions::{Exceptions, validate};
use crate::tools::TOOLS;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn paths(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(PathBuf::from).collect()
}

#[test]
fn each_package_gets_only_its_owned_files_and_default_entries_stay() -> TestResult {
    let files = paths(&[
        "package.json",
        "src/main.ts",
        "unused.ts",
        "app/package.json",
        "app/src/main.tsx",
        "app/src/item.test.tsx",
        "app/vite.config.ts",
        "README.md",
    ]);
    let config = parse(&scope("{}", Path::new(""), &files, &HashSet::new())?)?;
    assert_eq!(
        config["workspaces"]["."]["project"],
        json!(["src/main.ts", "unused.ts"])
    );
    assert_eq!(
        config["workspaces"]["app"]["project"],
        json!(["src/main.tsx", "src/item.test.tsx", "vite.config.ts",])
    );
    assert!(config["workspaces"]["app"].get("entry").is_none());
    assert!(config.get("vite").is_none());
    assert_eq!(config["ignore"][0], "**/*");
    assert!(
        config["ignore"]
            .as_array()
            .is_some_and(|items| items.contains(&json!("!app/package.json")))
    );
    Ok(())
}

#[test]
fn entry_paths_are_additive_and_rebased_per_package_root() -> TestResult {
    let files = paths(&[
        "one/package.json",
        "one/tools/run.ts",
        "two/package.json",
        "two/run.js",
    ]);
    let entry = rule_of("knip", "entry", "[\"one/tools/run.ts\", \"two/run.js\"]")?;
    let binaries = rule_of("knip", "ignoreBinaries", "[\"task\"]")?;
    let base = render(&[&entry, &binaries])?;
    let config = parse(&scope(&base, Path::new("one"), &files, &HashSet::new())?)?;
    let workspace = &config["workspaces"]["."];
    assert_eq!(workspace["entry"][2], "tools/run.ts");
    assert!(
        workspace["entry"][0]
            .as_str()
            .is_some_and(|entry| entry.starts_with("{index,cli,main}"))
    );
    assert_eq!(config["ignoreBinaries"], json!(["task"]));
    assert_eq!(
        config["ignore"],
        json!(["**/*", "!package.json", "!tools/run.ts"])
    );
    assert!(config.get("entry").is_none());
    Ok(())
}

#[test]
fn literal_paths_are_escaped_and_generated_configs_do_not_change_scope() -> TestResult {
    let mut files = paths(&["package.json", "src/[id].ts", "src/a(b)!.js"]);
    let before = scope("{}", Path::new(""), &files, &HashSet::new())?;
    files.push(PathBuf::from("knip.jsonc"));
    let generated = HashSet::from([Path::new("knip.jsonc")]);
    let after = scope("{}", Path::new(""), &files, &generated)?;
    assert_eq!(before, after);
    let config = parse(&after)?;
    assert_eq!(config["workspaces"]["."]["project"][0], "src/\\[id\\].ts");
    assert_eq!(
        config["workspaces"]["."]["project"][1],
        "src/a\\(b\\)\\!.js"
    );
    assert!(scope("invalid", Path::new(""), &[], &HashSet::new()).is_err());
    Ok(())
}

#[test]
fn duplicate_keys_and_invalid_entry_values_fail() -> TestResult {
    let rule = rule_of("knip", "entry", "[\"run.ts\"]")?;
    assert!(render(&[&rule, &rule]).is_err());
    for value in [
        "true",
        "[1]",
        "[\"\"]",
        "[\"*.ts\"]",
        "[\"missing.ts\"]",
        "[\"README.md\"]",
    ] {
        let listed = paths(&["run.ts", "README.md"]);
        let exceptions = Exceptions {
            rules: vec![rule_of("knip", "entry", value)?],
            ..Exceptions::default()
        };
        assert!(
            validate(&exceptions, TOOLS, &listed, &listed).is_err(),
            "{value}"
        );
    }
    let exceptions = Exceptions {
        rules: vec![rule],
        ..Exceptions::default()
    };
    let listed = paths(&["app/package.json", "run.ts"]);
    let unowned = validate(&exceptions, TOOLS, &listed, &listed);
    assert!(unowned.is_err_and(|error| {
        error
            .to_string()
            .contains("no discovered owning package.json")
    }));
    let listed = paths(&["package.json", "run.ts"]);
    validate(&exceptions, TOOLS, &listed, &listed)?;
    Ok(())
}

#[test]
fn ambiguous_workspace_names_fail_instead_of_applying_another_packages_scope() {
    for name in ["apps/[web]", "apps/a(b)", "apps/a*", "apps/!a"] {
        let files = paths(&[
            "package.json",
            &format!("{name}/package.json"),
            "apps/w/package.json",
            "apps/w/main.ts",
        ]);
        let result = scope("{}", Path::new(""), &files, &HashSet::new());
        assert!(
            result.is_err_and(|error| error.to_string().contains("contains glob characters")),
            "{name}"
        );
    }
}

#[test]
fn binary_names_must_be_explicit() -> TestResult {
    for value in [
        "[\"task\"]",
        "[\"*\"]",
        "[\"task*\"]",
        "[\"bin/task\"]",
        "[\"\"]",
    ] {
        let exceptions = Exceptions {
            rules: vec![rule_of("knip", "ignoreBinaries", value)?],
            ..Exceptions::default()
        };
        assert_eq!(
            validate(&exceptions, TOOLS, &[], &[]).is_ok(),
            value == "[\"task\"]"
        );
    }
    Ok(())
}

#[test]
fn scope_is_written_and_checked_in_each_package_root() -> TestResult {
    let dir = tempfile::tempdir()?;
    let tool = TOOLS
        .iter()
        .find(|tool| tool.name == "knip")
        .ok_or("missing knip")?;
    let selections = [crate::select::Selection::in_directories(
        tool,
        &["one", "two"],
    )];
    let mut files = paths(&[
        "one/package.json",
        "one/main.ts",
        "two/package.json",
        "two/main.js",
    ]);
    for name in ["one", "two"] {
        std::fs::create_dir(dir.path().join(name))?;
    }
    let rendered = render_all(TOOLS, &Exceptions::default(), &BTreeSet::new(), &[])?;
    write(dir.path(), &selections, &rendered, &files)?;
    assert_eq!(
        check_drift(dir.path(), &selections, &rendered, &files),
        Vec::<String>::new()
    );
    files.extend(paths(&[
        "one/knip.jsonc",
        "two/knip.jsonc",
        "one/.oxlintrc.json",
    ]));
    assert_eq!(
        check_drift(dir.path(), &selections, &rendered, &files),
        Vec::<String>::new()
    );
    files.push(PathBuf::from("one/new.ts"));
    let drift = check_drift(dir.path(), &selections, &rendered, &files);
    assert_eq!(drift.len(), 1);
    assert!(drift[0].starts_with("one/knip.jsonc differs"));
    Ok(())
}

#[test]
fn css_files_are_project_files_so_their_imports_are_followed() -> TestResult {
    let files = paths(&["package.json", "src/app/globals.css", "README.md", "a.scss"]);
    let config = parse(&scope("{}", Path::new(""), &files, &HashSet::new())?)?;
    assert_eq!(
        config["workspaces"]["."]["project"],
        json!(["src/app/globals.css"])
    );
    Ok(())
}
