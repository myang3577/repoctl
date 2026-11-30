use crate::tools::{
    CONFIG, Condition, Config, ConfigPass, Layout, Markers, Package, Scope, Source, Tool,
};

/// The latest Go release on the day of the work. It installs `go:` tools, and deadcode
/// runs with it. A module that needs a newer Go gets it through the toolchain switch of Go.
const GO: Package = Package {
    name: "go",
    version: "1.27.4",
};

const GO_PIN: &str = "Pin go in mise.toml, for example: go = \"1.27.4\"";

const VERSION: &[&str] = &["go", "version"];

const GO_GLOBS: &[&str] = &["**/*.go"];

/// Go files and the module files, so that a staged change of a module file runs the tool.
const MODULE_GLOBS: &[&str] = &["**/*.go", "**/go.mod", "**/go.sum"];

const MODULE: Scope = Scope::Directory {
    markers: Markers::FileName("go.mod"),
};

/// The entries are the same except for the name, the command, and the fix.
const BASE: Tool = Tool {
    name: "go",
    allow: None,
    source: Source::Project {
        toolchain: "go",
        install_hint: GO_PIN,
        version: VERSION,
        pinned: &[],
    },
    globs: MODULE_GLOBS,
    excludes: &[],
    scope: MODULE,
    prefix: "",
    check: &[],
    fix: None,
    config: None,
    others: &[],
    rule_keys: &[],
    extension: None,
    project_check: None,
    setup: &[],
    optional_paths: &[],
    layouts: &[],
    fails_on_output: false,
};

/// `gofmt -d` exits with 1 when a file differs. `gofmt -l` exits with 0.
pub(super) const GOFMT: Tool = Tool {
    name: "gofmt",
    allow: None,
    globs: GO_GLOBS,
    scope: Scope::Files,
    check: &["gofmt", "-d"],
    fix: Some(&["gofmt", "-w"]),
    ..BASE
};

pub(super) const GOLANGCI_LINT: Tool = Tool {
    name: "golangci-lint",
    allow: None,
    source: Source::Managed {
        package: "golangci-lint",
        version: "2.15.0",
        runtime: &[],
    },
    check: &["golangci-lint", "run", "--allow-parallel-runners", CONFIG],
    fix: Some(&[
        "golangci-lint",
        "run",
        "--allow-parallel-runners",
        "--fix",
        CONFIG,
    ]),
    config: Some(Config {
        content: include_str!("../configs/golangci.repoctl.yml"),
        path: ".golangci.yml",
        pass: ConfigPass::Flag("--config"),
    }),
    others: &[
        ".golangci.yml",
        ".golangci.yaml",
        ".golangci.toml",
        ".golangci.json",
    ],
    ..BASE
};

/// deadcode reports findings with exit status 0, so any output is a failure. The layout rules
/// choose the command for each module: a `main` package is the start of the analysis; a module
/// with only tests uses `-test`, which makes the test executables the start; a module with
/// neither has no start, so deadcode does not run.
pub(super) const DEADCODE: Tool = Tool {
    name: "deadcode",
    allow: None,
    source: Source::Managed {
        package: "go:golang.org/x/tools/cmd/deadcode",
        version: "0.52.0",
        runtime: &[GO],
    },
    check: &["deadcode"],
    layouts: &[
        Layout {
            when: Condition::GoMainPackage,
            args: &["./..."],
        },
        Layout {
            when: Condition::GoTestFile,
            args: &["-test", "./..."],
        },
    ],
    fails_on_output: true,
    ..BASE
};

pub(super) const GO_VET: Tool = Tool {
    name: "go-vet",
    allow: None,
    check: &["go", "vet", "./..."],
    ..BASE
};

pub(super) const GO_MOD_TIDY: Tool = Tool {
    name: "go-mod-tidy",
    allow: None,
    check: &["go", "mod", "tidy", "-diff"],
    fix: Some(&["go", "mod", "tidy"]),
    ..BASE
};
