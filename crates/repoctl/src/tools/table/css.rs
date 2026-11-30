use super::markdown::NODE;
use crate::tools::{CONFIG, Config, ConfigPass, LOCK_FILES, Scope, Source, Tool};

pub(super) const BIOME: Tool = Tool {
    name: "biome",
    allow: None,
    source: Source::Managed {
        package: "npm:@biomejs/biome",
        version: "2.5.15",
        runtime: &[NODE],
    },
    globs: &["**/*.css", "**/*.json", "**/*.jsonc"],
    excludes: LOCK_FILES,
    scope: Scope::Files,
    prefix: "",
    check: &["biome", "check", "--error-on-warnings", CONFIG],
    fix: Some(&["biome", "check", "--write", "--error-on-warnings", CONFIG]),
    config: Some(Config {
        content: include_str!("../configs/biome.repoctl.json"),
        path: "biome.json",
        pass: ConfigPass::Flag("--config-path"),
    }),
    others: &["biome.json", "biome.jsonc"],
    rule_keys: &[],
    extension: None,
    project_check: None,
    fails_on_output: false,
    setup: &[],
    optional_paths: &[],
    layouts: &[],
};
