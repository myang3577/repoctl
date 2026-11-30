use std::collections::HashSet;

use globset::Glob;

use super::languages::LANGUAGES;
use super::{CONFIG, ConfigPass, Coverage, Scope, Source, TOOLS, Tool};

fn placeholders(command: &[&str]) -> usize {
    command.iter().filter(|part| **part == CONFIG).count()
}

fn tool(name: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|tool| tool.name == name)
}

#[test]
fn typos_respects_binary_exclusions_in_check_and_fix() -> Result<(), &'static str> {
    let typos = tool("typos").ok_or("typos is not in the tool table")?;
    assert!(typos.check.contains(&"--force-exclude"));
    let fix = typos.fix.ok_or("typos has no fixer")?;
    assert!(fix.contains(&"--write-changes"));
    assert!(fix.contains(&"--force-exclude"));
    Ok(())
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
fn a_tool_with_a_flag_has_one_placeholder_in_each_command() {
    for tool in TOOLS {
        let expected = usize::from(matches!(
            tool.config.as_ref().map(|config| &config.pass),
            Some(ConfigPass::Flag(_))
        ));
        assert_eq!(placeholders(tool.check), expected, "{} check", tool.name);
        if let Some(fix) = tool.fix {
            assert_eq!(placeholders(fix), expected, "{} fix", tool.name);
        }
    }
}

#[test]
fn a_config_has_the_generated_comment_and_a_name_in_others() {
    for tool in TOOLS {
        let Some(config) = &tool.config else { continue };
        // A JSON file cannot have a comment.
        if config.path.rsplit('.').next() != Some("json") {
            assert!(
                config.content.contains("repoctl generates this file."),
                "{}",
                tool.name
            );
        }
        assert!(tool.others.contains(&config.path), "{}", tool.name);
    }
}

#[test]
fn a_toml_config_is_valid_toml() {
    for tool in TOOLS {
        if let Some(config) = tool
            .config
            .as_ref()
            .filter(|config| config.path.rsplit('.').next() == Some("toml"))
        {
            assert!(
                config.content.parse::<toml::Table>().is_ok(),
                "{}",
                tool.name
            );
        }
    }
}

#[test]
fn an_npm_package_has_node_in_its_runtime() {
    for tool in TOOLS {
        if let Source::Managed {
            package, runtime, ..
        } = &tool.source
            && package.starts_with("npm:")
        {
            assert!(
                runtime.iter().any(|package| package.name == "node"),
                "{}",
                tool.name
            );
        }
    }
}

#[test]
fn a_directory_tool_has_no_file_prefix_and_no_whole_tool_has_a_fix() {
    for tool in TOOLS {
        if matches!(tool.scope, Scope::Directory { .. }) {
            assert!(tool.prefix.is_empty(), "{}", tool.name);
        }
        if matches!(tool.scope, Scope::Whole) {
            assert!(tool.fix.is_none(), "{}", tool.name);
        }
    }
}

#[test]
fn a_coverage_names_an_entry_of_the_tool_table() {
    for language in LANGUAGES {
        for (category, coverage) in language.categories() {
            match coverage {
                Coverage::Tools(names) => {
                    assert!(!names.is_empty(), "{} {category}", language.name);
                    for name in *names {
                        assert!(tool(name).is_some(), "{} {category}: {name}", language.name);
                    }
                }
                Coverage::NotApplicable { reason } | Coverage::NotCovered { reason } => {
                    assert!(!reason.trim().is_empty(), "{} {category}", language.name);
                }
            }
        }
    }
}

/// The tools of these categories select by manifest and lock files, not by source files.
const BY_MANIFEST: [&str; 2] = ["unused dependencies", "dependency audit"];

#[test]
fn the_globs_of_a_tool_include_the_globs_of_its_language() {
    for language in LANGUAGES {
        for (category, coverage) in language.categories() {
            let Coverage::Tools(names) = coverage else {
                continue;
            };
            if BY_MANIFEST.contains(&category) {
                continue;
            }
            for name in *names {
                let globs = tool(name).map(|tool| tool.globs).unwrap_or_default();
                for glob in language.globs {
                    assert!(
                        globs.contains(glob),
                        "{} {category}: {name} has no glob {glob}",
                        language.name
                    );
                }
            }
        }
    }
}

#[test]
fn a_go_package_has_go_in_its_runtime() {
    for tool in TOOLS {
        if let Source::Managed {
            package, runtime, ..
        } = &tool.source
            && package.starts_with("go:")
        {
            assert!(
                runtime.iter().any(|package| package.name == "go"),
                "{}",
                tool.name
            );
        }
    }
}

#[test]
fn only_a_check_without_a_fix_fails_on_output() {
    for tool in TOOLS {
        if tool.fails_on_output {
            assert!(tool.fix.is_none(), "{}", tool.name);
        }
    }
}

#[test]
fn lock_files_excluded_from_data_tools_are_audited_by_osv_scanner() -> Result<(), &'static str> {
    let osv = tool("osv-scanner").ok_or("osv-scanner is not in the tool table")?;
    for lock in super::LOCK_FILES {
        assert!(osv.globs.contains(lock), "osv-scanner missing {lock}");
    }
    Ok(())
}

#[test]
fn structlint_globs_match_supported_extensions() -> Result<(), &'static str> {
    let entry = tool("structlint").ok_or("structlint is not in the tool table")?;
    let expected: HashSet<String> = structlint::EXTENSIONS
        .iter()
        .map(|extension| format!("**/*.{extension}"))
        .collect();
    let actual: HashSet<String> = entry.globs.iter().map(|glob| (*glob).to_owned()).collect();
    assert_eq!(actual, expected);
    Ok(())
}
