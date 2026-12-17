use crate::tools::{
    CONFIG, Config, ConfigPass, Extension, Markers, ProjectCheck, Scope, Source, Tool,
};

const RUST_PIN: &str = "Pin Rust in mise.toml with the components that repoctl needs, for example: \
                        rust = { version = \"1.99.1\", profile = \"minimal\", components = \
                        \"clippy,rustfmt\" }";

pub(super) const RUSTFMT: Tool = Tool {
    name: "rustfmt",
    allow: None,
    source: Source::Project {
        toolchain: "rust",
        install_hint: RUST_PIN,
        version: &["rustfmt", "--version"],
        pinned: &[],
    },
    globs: &["**/*.rs"],
    excludes: &[],
    scope: Scope::Files,
    prefix: "",
    check: &["rustfmt", "--check", "--color", "never", CONFIG],
    fix: Some(&["rustfmt", CONFIG]),
    config: Some(Config {
        content: include_str!("../configs/rustfmt.repoctl.toml"),
        path: "rustfmt.toml",
        pass: ConfigPass::Flag("--config-path"),
    }),
    others: &["rustfmt.toml", ".rustfmt.toml"],
    rule_keys: &[],
    extension: None,
    project_check: None,
    fails_on_output: false,
    setup: &[],
    optional_paths: &[],
    layouts: &[],
};

pub(super) const CLIPPY: Tool = Tool {
    name: "clippy",
    allow: None,
    source: Source::Project {
        toolchain: "rust",
        install_hint: RUST_PIN,
        version: &["cargo", "clippy", "--version"],
        pinned: &[],
    },
    globs: &["**/*.rs", "**/Cargo.toml", "**/Cargo.lock"],
    excludes: &[],
    scope: Scope::Directory {
        markers: Markers::CargoRoot,
    },
    prefix: "",
    check: &[
        "cargo",
        "clippy",
        "--all-targets",
        "--locked",
        "--",
        "-D",
        "warnings",
    ],
    fix: Some(&[
        "cargo",
        "clippy",
        "--fix",
        "--allow-dirty",
        "--allow-staged",
        "--all-targets",
        "--locked",
    ]),
    config: Some(Config {
        content: include_str!("../configs/clippy.repoctl.toml"),
        path: "clippy.toml",
        pass: ConfigPass::Env("CLIPPY_CONF_DIR"),
    }),
    others: &["clippy.toml", ".clippy.toml"],
    rule_keys: &[
        "disallowed-types",
        "disallowed-methods",
        "disallowed-macros",
    ],
    extension: None,
    project_check: Some(ProjectCheck::CargoLints),
    fails_on_output: false,
    setup: &[],
    optional_paths: &[],
    layouts: &[],
};

pub(super) const CARGO_MACHETE: Tool = Tool {
    name: "cargo-machete",
    allow: None,
    source: Source::Managed {
        package: "github:bnjbvr/cargo-machete",
        version: "0.9.2",
        runtime: &[],
    },
    globs: &["**/Cargo.toml"],
    excludes: &[],
    scope: Scope::Directory {
        markers: Markers::CargoRoot,
    },
    prefix: "",
    check: &["cargo-machete"],
    fix: Some(&["cargo-machete", "--fix"]),
    config: None,
    others: &[
        "Cargo.toml:package.metadata.cargo-machete",
        "Cargo.toml:workspace.metadata.cargo-machete",
    ],
    rule_keys: &[],
    extension: None,
    project_check: None,
    fails_on_output: false,
    setup: &[],
    optional_paths: &[],
    layouts: &[],
};

/// The advisory check downloads the `RustSec` database, so it needs the network, also in the
/// hook. A `sources.allow-git` entry is not a commit approval: cargo-deny compares host and
/// path only, and `rev` does not need a full hash. Pin and review full commits in Cargo.lock.
pub(super) const CARGO_DENY: Tool = Tool {
    name: "cargo-deny",
    allow: None,
    source: Source::Managed {
        package: "cargo-deny",
        version: "0.20.2",
        runtime: &[],
    },
    globs: &["**/Cargo.toml", "**/Cargo.lock"],
    excludes: &[],
    scope: Scope::Directory {
        markers: Markers::CargoRoot,
    },
    prefix: "",
    check: &[
        "cargo-deny",
        "--locked",
        CONFIG,
        "check",
        "advisories",
        "licenses",
        "bans",
        "sources",
    ],
    fix: None,
    config: Some(Config {
        content: include_str!("../configs/deny.repoctl.toml"),
        path: "deny.toml",
        pass: ConfigPass::Flag("--config"),
    }),
    others: &["deny.toml", ".deny.toml"],
    rule_keys: &["sources.allow-git", "bans.skip", "advisories.ignore"],
    extension: Some(Extension::Licenses),
    project_check: None,
    fails_on_output: false,
    setup: &[],
    optional_paths: &[],
    layouts: &[],
};
