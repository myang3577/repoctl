use super::shared::NODE;
use crate::tools::{
    AllowSupport, CONFIG, Config, ConfigPass, Markers, Package, ProjectCheck, Scope, Setup, Source,
    Tool,
};

/// The latest `oxlint-tsgolint` on the day of the work. oxlint runs it for type-aware rules.
const TSGOLINT: Package = Package {
    name: "npm:oxlint-tsgolint",
    version: "7.0.2006",
};

const TSC_PIN: &str = "Pin node in mise.toml, for example: node = \"26.13.1\", add `typescript` \
                       to devDependencies, and run the package install of the project.";

const KNIP_PIN: &str = "Pin node in mise.toml, for example: node = \"26.13.1\", add `knip` to \
                        devDependencies, and run the package install of the project.";

const MODULES: &[Setup] = &[Setup {
    path: "node_modules",
    hint: "Run the package install of the project, such as `npm install` or `pnpm install`.",
}];

/// oxlint has no `import/no-restricted-paths`. A `no-restricted-imports` pattern from
/// `repoctl.toml` matches the text of the import path, not the resolved file: `**/features/**`
/// matches `../features/x`.
pub(super) const OXLINT: Tool = Tool {
    name: "oxlint",
    allow: Some(AllowSupport::Oxlint),
    source: Source::Managed {
        package: "oxlint",
        version: "1.93.0",
        runtime: &[NODE, TSGOLINT],
    },
    globs: &[
        "**/*.ts", "**/*.mts", "**/*.cts", "**/*.tsx", "**/*.js", "**/*.mjs", "**/*.cjs",
        "**/*.jsx",
    ],
    setup: &[],
    optional_paths: &[],
    layouts: &[],
    excludes: &[],
    scope: Scope::Files,
    prefix: "",
    check: &[
        "oxlint",
        "-f",
        "unix",
        "--type-aware",
        "--deny-warnings",
        "--report-unused-disable-directives-severity=error",
        CONFIG,
    ],
    fix: Some(&[
        "oxlint",
        "-f",
        "unix",
        "--type-aware",
        "--deny-warnings",
        "--report-unused-disable-directives-severity=error",
        "--fix",
        // These upstream fixes can change behavior, typed API calls, or test imports. The check
        // still reports the six rules: fix their findings by hand.
        "--allow",
        "vitest/consistent-test-it",
        "--allow",
        "vitest/prefer-called-with",
        "--allow",
        "vitest/prefer-strict-boolean-matchers",
        "--allow",
        "vitest/prefer-mock-return-shorthand",
        "--allow",
        "unicorn/prefer-dom-node-dataset",
        "--allow",
        "unicorn/no-useless-undefined",
        CONFIG,
    ]),
    config: Some(Config {
        content: include_str!("../configs/oxlint.repoctl.jsonc"),
        path: ".oxlintrc.json",
        pass: ConfigPass::Flag("-c"),
    }),
    rule_keys: &[
        "rules.eslint/no-restricted-imports",
        "rules.eslint/no-restricted-globals",
        "rules.typescript/no-restricted-types",
    ],
    others: &[
        ".oxlintrc.json",
        ".oxlintrc.jsonc",
        "oxlint.config.ts",
        "oxlint.config.mts",
    ],
    extension: None,
    project_check: None,
    fails_on_output: false,
};

pub(super) const TSC: Tool = Tool {
    name: "tsc",
    allow: None,
    source: Source::Project {
        toolchain: "node",
        install_hint: TSC_PIN,
        version: &["npx", "--no", "--", "tsc", "--version"],
        pinned: &[],
    },
    globs: &[
        "**/*.ts",
        "**/*.mts",
        "**/*.cts",
        "**/*.tsx",
        "**/*.js",
        "**/*.mjs",
        "**/*.cjs",
        "**/*.jsx",
        "**/tsconfig.json",
        "**/package.json",
    ],
    excludes: &[],
    scope: Scope::Directory {
        markers: Markers::FileName("tsconfig.json"),
    },
    prefix: "",
    check: &[
        "npx",
        "--no",
        "--",
        "tsc",
        "--noEmit",
        "-p",
        "tsconfig.json",
    ],
    fix: None,
    config: None,
    others: &[],
    rule_keys: &[],
    extension: None,
    project_check: Some(ProjectCheck::TsConfig),
    fails_on_output: false,
    setup: MODULES,
    optional_paths: &[],
    layouts: &[],
};

pub(super) const KNIP: Tool = Tool {
    name: "knip",
    allow: None,
    source: Source::Project {
        toolchain: "node",
        install_hint: KNIP_PIN,
        version: &["npx", "--no", "--", "knip", "--version"],
        pinned: &[],
    },
    globs: &[
        "**/*.ts",
        "**/*.mts",
        "**/*.cts",
        "**/*.tsx",
        "**/*.js",
        "**/*.mjs",
        "**/*.cjs",
        "**/*.jsx",
        "**/package.json",
    ],
    excludes: &[],
    scope: Scope::Directory {
        markers: Markers::PackageRoot,
    },
    prefix: "",
    check: &["npx", "--no", "--", "knip", "--no-progress", CONFIG],
    // Knip cannot see dependencies that only non-JavaScript files use, so it must not
    // remove dependencies by itself.
    fix: Some(&[
        "npx",
        "--no",
        "--",
        "knip",
        "--fix",
        "--fix-type",
        "exports,types",
        CONFIG,
    ]),
    config: Some(Config {
        content: include_str!("../configs/knip.repoctl.jsonc"),
        path: "knip.jsonc",
        pass: ConfigPass::Flag("-c"),
    }),
    others: &[
        "knip.json",
        "knip.jsonc",
        ".knip.json",
        ".knip.jsonc",
        "knip.ts",
        "knip.js",
        "knip.config.ts",
        "knip.config.js",
        "package.json:knip",
    ],
    rule_keys: &["entry", "ignoreBinaries"],
    extension: None,
    project_check: None,
    fails_on_output: false,
    setup: MODULES,
    optional_paths: &[],
    layouts: &[],
};
