//! The entries of the tool table, in files by content.

mod css;
mod general;
mod go;
mod html;
mod markdown;
mod python;
mod rust;
mod shared;
mod toml;
mod typescript;
mod yaml;

use super::Tool;

/// All tools, in output and initial fix order. Formatters run again after all fixers.
pub(crate) const TOOLS: &[Tool] = &[
    rust::RUSTFMT,
    markdown::OXFMT,
    go::GOFMT,
    python::RUFF_FORMAT,
    css::BIOME,
    rust::CLIPPY,
    typescript::OXLINT,
    go::GOLANGCI_LINT,
    go::DEADCODE,
    rust::CARGO_MACHETE,
    rust::CARGO_DENY,
    general::OSV_SCANNER,
    typescript::TSC,
    go::GO_VET,
    go::GO_MOD_TIDY,
    typescript::KNIP,
    markdown::MARKDOWNLINT,
    yaml::YAMLLINT,
    yaml::ACTIONLINT,
    yaml::ZIZMOR,
    toml::TOMBI,
    html::HTML_VALIDATE,
    python::RUFF,
    python::TY,
    python::VULTURE,
    python::DEPTRY,
    general::STRUCTLINT,
    general::TYPOS,
    general::GITLEAKS,
    general::JSCPD,
    general::LYCHEE,
];
