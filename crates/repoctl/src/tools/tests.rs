use std::collections::HashSet;

use globset::Glob;

use super::{CONFIG, TOOLS};

fn placeholders(command: &[&str]) -> usize {
    command.iter().filter(|part| **part == CONFIG).count()
}

#[test]
fn names_are_unique() {
    let names: HashSet<&str> = TOOLS.iter().map(|tool| tool.name).collect();
    assert_eq!(names.len(), TOOLS.len());
}

#[test]
fn globs_compile() {
    for tool in TOOLS {
        for glob in tool.globs {
            assert!(Glob::new(glob).is_ok(), "{}: {glob}", tool.name);
        }
    }
}

#[test]
fn a_tool_with_a_config_has_one_placeholder_in_each_command() {
    for tool in TOOLS {
        let expected = usize::from(tool.config.is_some());
        assert_eq!(placeholders(tool.check), expected, "{} check", tool.name);
        if let Some(fix) = tool.fix {
            assert_eq!(placeholders(fix), expected, "{} fix", tool.name);
        }
    }
}

#[test]
fn a_config_starts_with_the_generated_comment_and_uses_a_name_in_others() {
    for tool in TOOLS {
        let Some(config) = &tool.config else { continue };
        assert!(config.content.starts_with("# repoctl generates this file."));
        assert!(tool.others.contains(&config.path), "{}", tool.name);
    }
}

#[test]
fn ruff_config_is_valid_toml() {
    for tool in TOOLS {
        if let Some(config) = &tool.config {
            assert!(
                config.content.parse::<toml::Table>().is_ok(),
                "{}",
                tool.name
            );
        }
    }
}
