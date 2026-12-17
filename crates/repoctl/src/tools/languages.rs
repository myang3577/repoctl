//! The language table: for each language, the tool or the reason for each category.
//!
//! To add a language, add its entry here, its tools in `table/`, their embedded configs in
//! `configs/`, and CLI tests in `tests/cli/languages/`. A Go-like toolchain needs a fixture.

use std::path::PathBuf;
use std::sync::OnceLock;

use globset::GlobSet;

use crate::error::Result;
use crate::tools::{LOCK_FILES, WORKFLOWS, cached_pairs, compile_pair};

/// One language and its coverage.
pub(crate) struct Language {
    pub(crate) name: &'static str,
    /// The files of the language, such as "**/*.rs".
    pub(crate) globs: &'static [&'static str],
    /// Files that match `globs` but that are not files of the language, such as lock files.
    pub(crate) excludes: &'static [&'static str],
    pub(crate) format: Coverage,
    pub(crate) lint: Coverage,
    pub(crate) type_check: Coverage,
    pub(crate) dead_code: Coverage,
    pub(crate) unused_dependencies: Coverage,
    pub(crate) dependency_audit: Coverage,
    pub(crate) structure: Coverage,
}

/// How a language is covered in one category of checks.
pub(crate) enum Coverage {
    /// The names of entries in the tool table. Each category has at least one name.
    Tools(&'static [&'static str]),
    /// The category does not apply, such as type checks for Markdown.
    NotApplicable { reason: &'static str },
    /// The category applies, but repoctl has no tool for it. The reason says why.
    NotCovered { reason: &'static str },
}

impl Language {
    /// The categories of the language with their names, in a fixed order.
    pub(crate) fn categories(&self) -> [(&'static str, &Coverage); 7] {
        [
            ("format", &self.format),
            ("lint", &self.lint),
            ("type check", &self.type_check),
            ("dead code", &self.dead_code),
            ("unused dependencies", &self.unused_dependencies),
            ("dependency audit", &self.dependency_audit),
            ("structure", &self.structure),
        ]
    }
}

const NOT_CSS: &str = "CSS has no code that these tools check";
const NOT_MARKDOWN: &str = "Markdown has no code";
const NOT_DATA: &str = "the files hold data, not code";
const NO_DEPENDENCIES: &str = "the files declare no dependencies of their own";
const NOT_SOURCE: &str = "structlint checks source code only";
const NO_SCHEMA_TOOL: &str =
    "no widely used tool selects a JSON schema by file name and pins the schema version";

const fn not_applicable(reason: &'static str) -> Coverage {
    Coverage::NotApplicable { reason }
}

const fn not_covered(reason: &'static str) -> Coverage {
    Coverage::NotCovered { reason }
}

/// All languages that repoctl covers.
pub(crate) const LANGUAGES: &[Language] = &[
    Language {
        name: "Rust",
        globs: &["**/*.rs"],
        excludes: &[],
        format: Coverage::Tools(&["rustfmt"]),
        lint: Coverage::Tools(&["clippy"]),
        type_check: Coverage::Tools(&["clippy"]),
        dead_code: Coverage::Tools(&["clippy"]),
        unused_dependencies: Coverage::Tools(&["cargo-machete"]),
        dependency_audit: Coverage::Tools(&["cargo-deny"]),
        structure: Coverage::Tools(&["structlint"]),
    },
    Language {
        name: "TypeScript and JavaScript",
        globs: &[
            "**/*.ts", "**/*.mts", "**/*.cts", "**/*.tsx", "**/*.js", "**/*.mjs", "**/*.cjs",
            "**/*.jsx",
        ],
        excludes: &[],
        format: Coverage::Tools(&["oxfmt"]),
        lint: Coverage::Tools(&["oxlint"]),
        type_check: Coverage::Tools(&["tsc"]),
        dead_code: Coverage::Tools(&["knip"]),
        unused_dependencies: Coverage::Tools(&["knip"]),
        dependency_audit: Coverage::Tools(&["osv-scanner"]),
        structure: Coverage::Tools(&["structlint"]),
    },
    Language {
        name: "Go",
        globs: &["**/*.go"],
        excludes: &[],
        format: Coverage::Tools(&["gofmt"]),
        lint: Coverage::Tools(&["golangci-lint"]),
        type_check: Coverage::Tools(&["go-vet"]),
        dead_code: Coverage::Tools(&["golangci-lint", "deadcode"]),
        unused_dependencies: Coverage::Tools(&["go-mod-tidy"]),
        dependency_audit: Coverage::Tools(&["osv-scanner"]),
        structure: Coverage::Tools(&["structlint"]),
    },
    Language {
        name: "Python",
        globs: &["**/*.py", "**/*.pyi"],
        excludes: &[],
        format: Coverage::Tools(&["ruff-format"]),
        lint: Coverage::Tools(&["ruff"]),
        type_check: Coverage::Tools(&["ty"]),
        dead_code: Coverage::Tools(&["vulture"]),
        unused_dependencies: Coverage::Tools(&["deptry"]),
        dependency_audit: Coverage::Tools(&["osv-scanner"]),
        structure: Coverage::Tools(&["structlint"]),
    },
    Language {
        name: "Markdown",
        globs: &["**/*.md"],
        excludes: &[],
        format: Coverage::Tools(&["oxfmt"]),
        lint: Coverage::Tools(&["markdownlint-cli2"]),
        type_check: not_applicable(NOT_MARKDOWN),
        dead_code: not_applicable(NOT_MARKDOWN),
        unused_dependencies: not_applicable("Markdown has no dependencies"),
        dependency_audit: not_applicable("Markdown has no dependencies"),
        structure: not_applicable(NOT_SOURCE),
    },
    Language {
        name: "CSS",
        globs: &["**/*.css"],
        excludes: &[],
        format: Coverage::Tools(&["biome"]),
        lint: Coverage::Tools(&["biome"]),
        type_check: not_applicable(NOT_CSS),
        dead_code: not_applicable(NOT_CSS),
        unused_dependencies: not_applicable("CSS has no dependencies"),
        dependency_audit: not_applicable("CSS has no dependencies"),
        structure: not_applicable(NOT_SOURCE),
    },
    Language {
        name: "JSON",
        globs: &["**/*.json", "**/*.jsonc"],
        excludes: LOCK_FILES,
        format: Coverage::Tools(&["oxfmt"]),
        lint: Coverage::Tools(&["biome"]),
        type_check: not_covered(NO_SCHEMA_TOOL),
        dead_code: not_applicable(NOT_DATA),
        unused_dependencies: not_applicable(NO_DEPENDENCIES),
        dependency_audit: not_applicable(NO_DEPENDENCIES),
        structure: not_applicable(NOT_SOURCE),
    },
    Language {
        name: "YAML",
        globs: &["**/*.yml", "**/*.yaml"],
        excludes: LOCK_FILES,
        format: Coverage::Tools(&["oxfmt"]),
        lint: Coverage::Tools(&["yamllint"]),
        type_check: not_covered(NO_SCHEMA_TOOL),
        dead_code: not_applicable(NOT_DATA),
        unused_dependencies: not_applicable(NO_DEPENDENCIES),
        dependency_audit: not_applicable(NO_DEPENDENCIES),
        structure: not_applicable(NOT_SOURCE),
    },
    Language {
        name: "GitHub Actions",
        globs: WORKFLOWS,
        excludes: &[],
        format: Coverage::Tools(&["oxfmt"]),
        lint: Coverage::Tools(&["actionlint", "zizmor"]),
        type_check: Coverage::Tools(&["actionlint"]),
        dead_code: not_applicable("a workflow has no definitions that other code uses"),
        unused_dependencies: not_applicable("each action that a step names is used by that step"),
        dependency_audit: not_covered(
            "zizmor runs offline, and its audit of known vulnerable actions needs the GitHub API",
        ),
        structure: not_applicable(NOT_SOURCE),
    },
    Language {
        name: "TOML",
        globs: &["**/*.toml"],
        excludes: &[],
        format: Coverage::Tools(&["oxfmt"]),
        lint: Coverage::Tools(&["tombi"]),
        type_check: Coverage::Tools(&["tombi"]),
        dead_code: not_applicable(NOT_DATA),
        unused_dependencies: not_applicable(NO_DEPENDENCIES),
        dependency_audit: not_applicable(NO_DEPENDENCIES),
        structure: not_applicable(NOT_SOURCE),
    },
    Language {
        name: "HTML",
        globs: &["**/*.html"],
        excludes: &[],
        format: Coverage::Tools(&["oxfmt"]),
        lint: Coverage::Tools(&["html-validate"]),
        type_check: not_applicable("HTML has no types"),
        dead_code: not_applicable("HTML has no definitions that other code uses"),
        unused_dependencies: not_applicable("HTML has no dependencies"),
        dependency_audit: not_applicable("HTML has no dependencies"),
        structure: not_applicable(NOT_SOURCE),
    },
];

fn compiled_languages() -> Result<&'static [(GlobSet, Option<GlobSet>)]> {
    static CACHE: OnceLock<Vec<(GlobSet, Option<GlobSet>)>> = OnceLock::new();
    cached_pairs(&CACHE, LANGUAGES, |language| {
        compile_pair(language.globs, language.excludes, "invalid language glob")
    })
}

/// The languages that have at least one file in `files`, in the order of the table.
pub(crate) fn detected(files: &[PathBuf]) -> Result<Vec<&'static Language>> {
    let mut found = Vec::new();
    for (language, (globs, excludes)) in LANGUAGES.iter().zip(compiled_languages()?) {
        if files.iter().any(|file| {
            globs.is_match(file) && excludes.as_ref().is_none_or(|ex| !ex.is_match(file))
        }) {
            found.push(language);
        }
    }
    Ok(found)
}
