use super::shared::NODE;
use crate::tools::{BuiltIn, CONFIG, Config, ConfigPass, Extension, Scope, Source, Tool};

/// Needs the network, also in the hook. It does not read `Cargo.lock`, because cargo-deny
/// audits Rust, so each advisory is reported one time.
pub(super) const OSV_SCANNER: Tool = Tool {
    name: "osv-scanner",
    allow: None,
    source: Source::Managed {
        package: "osv-scanner",
        version: "2.7.1",
        runtime: &[],
    },
    // cargo-deny audits Cargo.lock: it also reports yanked crates, which osv-scanner does not.
    globs: &[
        "**/uv.lock",
        "**/package-lock.json",
        "**/npm-shrinkwrap.json",
        "**/pnpm-lock.yaml",
        "**/bun.lock",
        "**/go.mod",
    ],
    excludes: &[],
    scope: Scope::Whole,
    prefix: "",
    check: &["osv-scanner", "scan", "source", CONFIG],
    fix: None,
    config: Some(Config {
        content: include_str!("../configs/osv-scanner.repoctl.toml"),
        path: "osv-scanner.toml",
        pass: ConfigPass::Flag("--config"),
    }),
    others: &["osv-scanner.toml"],
    rule_keys: &["IgnoredVulns"],
    extension: None,
    project_check: None,
    fails_on_output: false,
    setup: &[],
    optional_paths: &[],
    layouts: &[],
};

pub(super) const STRUCTLINT: Tool = Tool {
    name: "structlint",
    allow: None,
    source: Source::BuiltIn(BuiltIn::Structlint),
    globs: &[
        "**/*.rs", "**/*.py", "**/*.pyi", "**/*.js", "**/*.mjs", "**/*.cjs", "**/*.jsx", "**/*.ts",
        "**/*.mts", "**/*.cts", "**/*.tsx", "**/*.go",
    ],
    excludes: &[],
    scope: Scope::Files,
    prefix: "",
    check: &[],
    fix: None,
    config: None,
    others: &[],
    rule_keys: &[],
    extension: None,
    project_check: None,
    fails_on_output: false,
    setup: &[],
    optional_paths: &[],
    layouts: &[],
};

/// `--force-exclude` keeps the binary exclusions of typos for explicit paths, so that
/// `--write-changes` cannot change a binary asset. `--isolated` stops typos from reading a
/// `_typos.toml` in a parent directory or a subdirectory.
pub(super) const TYPOS: Tool = Tool {
    name: "typos",
    allow: None,
    source: Source::Managed {
        package: "typos",
        version: "1.52.2",
        runtime: &[],
    },
    globs: &["**/*"],
    excludes: &[],
    scope: Scope::Files,
    prefix: "",
    check: &[
        "typos",
        "--isolated",
        "--color",
        "never",
        "--force-exclude",
        CONFIG,
    ],
    fix: Some(&[
        "typos",
        "--isolated",
        "--write-changes",
        "--force-exclude",
        CONFIG,
    ]),
    config: Some(Config {
        content: include_str!("../configs/typos.repoctl.toml"),
        path: "typos.toml",
        pass: ConfigPass::Flag("--config"),
    }),
    others: &[
        "typos.toml",
        "_typos.toml",
        ".typos.toml",
        "Cargo.toml:package.metadata.typos",
        "Cargo.toml:workspace.metadata.typos",
        "pyproject.toml:tool.typos",
    ],
    rule_keys: &[],
    extension: Some(Extension::Words),
    project_check: None,
    fails_on_output: false,
    setup: &[],
    optional_paths: &[],
    layouts: &[],
};

/// `gitleaks git`, the mode for hooks and CI. `gitleaks dir` scans the whole directory when it
/// gets two or more paths (gitleaks issue #1888) and does not respect `.gitignore`. `protect`
/// and `detect` are deprecated. The full history of the default branch is not scanned: that
/// is a one-time scan in the onboarding.
pub(super) const GITLEAKS: Tool = Tool {
    name: "gitleaks",
    allow: None,
    source: Source::Managed {
        package: "gitleaks",
        version: "8.30.1",
        runtime: &[],
    },
    globs: &["**/*"],
    excludes: &[],
    scope: Scope::Repository,
    prefix: "",
    check: &[
        "gitleaks",
        "git",
        "--no-banner",
        "--no-color",
        "--verbose",
        "--log-level",
        "warn",
        "--redact",
        CONFIG,
    ],
    fix: None,
    config: Some(Config {
        content: include_str!("../configs/gitleaks.repoctl.toml"),
        path: ".gitleaks.toml",
        pass: ConfigPass::Flag("--config"),
    }),
    others: &[".gitleaks.toml", ".gitleaksignore"],
    // Each `allowlists` entry becomes an `[[allowlists]]` table that allows exact secrets in
    // named files only, optionally for named rules.
    rule_keys: &["allowlists"],
    extension: None,
    project_check: None,
    fails_on_output: false,
    setup: &[],
    optional_paths: &[],
    layouts: &[],
};

pub(super) const JSCPD: Tool = Tool {
    name: "jscpd",
    allow: None,
    source: Source::Managed {
        package: "npm:jscpd",
        version: "5.4.3",
        runtime: &[NODE],
    },
    globs: &[
        "**/*.rs", "**/*.py", "**/*.pyi", "**/*.ts", "**/*.mts", "**/*.cts", "**/*.tsx", "**/*.js",
        "**/*.mjs", "**/*.cjs", "**/*.jsx", "**/*.go",
    ],
    excludes: &[],
    scope: Scope::Whole,
    prefix: "",
    check: &["jscpd", "--no-colors", CONFIG],
    fix: None,
    config: Some(Config {
        content: include_str!("../configs/jscpd.json"),
        path: ".jscpd.json",
        pass: ConfigPass::Flag("--config"),
    }),
    others: &[".jscpd.json", "package.json:jscpd"],
    rule_keys: &[],
    extension: None,
    project_check: None,
    fails_on_output: false,
    setup: &[],
    optional_paths: &[],
    layouts: &[],
};

pub(super) const LYCHEE: Tool = Tool {
    name: "lychee",
    allow: None,
    source: Source::Managed {
        package: "lychee",
        version: "0.24.2",
        runtime: &[],
    },
    globs: &["**/*.md"],
    excludes: &[],
    scope: Scope::Files,
    prefix: "",
    check: &["lychee", "--no-progress", CONFIG],
    fix: None,
    config: Some(Config {
        content: include_str!("../configs/lychee.repoctl.toml"),
        path: "lychee.toml",
        pass: ConfigPass::Flag("--config"),
    }),
    others: &["lychee.toml"],
    rule_keys: &[],
    extension: None,
    project_check: None,
    fails_on_output: false,
    setup: &[],
    optional_paths: &[],
    layouts: &[],
};
