//! The Python entries of the tool table.

use super::{Scope, Source, TOOLS, Tool};

fn tool(name: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|tool| tool.name == name)
}

#[test]
fn tools_with_one_config_path_have_the_same_config_and_others() {
    for first in TOOLS {
        for second in TOOLS {
            let (Some(a), Some(b)) = (&first.config, &second.config) else {
                continue;
            };
            if first.name != second.name && a.path == b.path {
                assert_eq!(a.content, b.content, "{} {}", first.name, second.name);
                assert_eq!(
                    first.others, second.others,
                    "{} {}",
                    first.name, second.name
                );
            }
        }
    }
}

#[test]
fn ruff_format_shares_the_config_of_ruff_and_comes_before_it() {
    let names: Vec<&str> = TOOLS.iter().map(|tool| tool.name).collect();
    let before = names.iter().position(|name| *name == "ruff-format");
    assert!(before < names.iter().position(|name| *name == "ruff"));
    let format = tool("ruff-format").and_then(|tool| tool.config.as_ref());
    let lint = tool("ruff").and_then(|tool| tool.config.as_ref());
    assert!(format.is_some_and(|config| lint.is_some_and(|other| config.path == other.path)));
    assert!(tool("ruff-format").is_some_and(|tool| tool.rule_keys.is_empty()));
}

#[test]
fn ruff_and_ruff_format_use_one_version() {
    let version = |name| match tool(name).map(|tool| &tool.source) {
        Some(Source::Managed { version, .. }) => *version,
        _ => "",
    };
    assert_eq!(version("ruff"), version("ruff-format"));
    assert_ne!(version("ruff"), "");
}

#[test]
fn deptry_pins_one_version_in_its_commands_and_its_package_list() {
    let deptry = tool("deptry");
    let (version, pinned) = match deptry.map(|tool| &tool.source) {
        Some(Source::Project {
            version, pinned, ..
        }) => (*version, *pinned),
        _ => (&[][..], &[][..]),
    };
    let names: Vec<(&str, &str)> = pinned
        .iter()
        .map(|package| (package.name, package.version))
        .collect();
    assert_eq!(names.len(), 1);
    assert_eq!(names[0].0, "pipx:deptry");
    let argument = format!("deptry=={}", names[0].1);
    assert!(version.contains(&argument.as_str()));
    let check = deptry.map(|tool| tool.check).unwrap_or_default();
    assert!(check.contains(&argument.as_str()));
    assert!(check.contains(&"--locked"));
    assert!(check.contains(&"--no-ansi"));
    assert!(deptry.is_some_and(|tool| tool.fix.is_none()));
}

#[test]
fn ty_and_deptry_run_in_each_pyproject_directory_and_vulture_in_one_run() {
    for name in ["ty", "deptry"] {
        assert!(
            tool(name).is_some_and(|tool| matches!(tool.scope, Scope::Directory { .. })),
            "{name}"
        );
    }
    assert!(tool("vulture").is_some_and(|tool| matches!(tool.scope, Scope::Whole)));
}

#[test]
fn vulture_installs_through_uv() {
    let runtime = match tool("vulture").map(|tool| &tool.source) {
        Some(Source::Managed { runtime, .. }) => *runtime,
        _ => &[],
    };
    assert!(runtime.iter().any(|package| package.name == "uv"));
}

#[test]
fn only_deptry_gets_the_src_directory_when_it_exists() {
    for tool in TOOLS {
        let expected: &[&str] = if tool.name == "deptry" { &["src"] } else { &[] };
        assert_eq!(tool.optional_paths, expected, "{}", tool.name);
    }
}
