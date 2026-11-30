use crate::tools::{
    AllowSupport, CONFIG, Config, ConfigPass, Markers, Package, Scope, Setup, Source, Tool,
};

const GLOBS: &[&str] = &["**/*.py", "**/*.pyi"];

/// The latest uv on the day of the work. The `pipx:` backend of mise needs uv to install a
/// tool.
pub(super) const UV: Package = Package {
    name: "uv",
    version: "0.13.7",
};

/// The version of deptry. A macro holds it in one place, because `concat!` takes a
/// literal and both the command and the package list need it.
macro_rules! deptry_version {
    () => {
        "0.25.1"
    };
}

const UV_PIN: &str = "Pin uv in mise.toml, for example: uv = \"0.13.7\"";

/// The generated file of `ruff` and `ruff-format`. The two entries share one path, so
/// repoctl writes and checks it one time.
const RUFF_CONFIG: Config = Config {
    content: include_str!("../configs/ruff.repoctl.toml"),
    path: "ruff.toml",
    pass: ConfigPass::Flag("--config"),
};

/// `ruff` and `ruff-format` are two commands of one ruff release.
const RUFF_SOURCE: Source = Source::Managed {
    package: "ruff",
    version: "0.17.4",
    runtime: &[],
};

const RUFF_OTHERS: &[&str] = &["ruff.toml", ".ruff.toml", "pyproject.toml:tool.ruff"];

pub(super) const RUFF_FORMAT: Tool = Tool {
    name: "ruff-format",
    allow: None,
    source: RUFF_SOURCE,
    globs: GLOBS,
    excludes: &[],
    scope: Scope::Files,
    prefix: "",
    check: &["ruff", "format", "--check", CONFIG],
    fix: Some(&["ruff", "format", CONFIG]),
    config: Some(RUFF_CONFIG),
    others: RUFF_OTHERS,
    rule_keys: &[],
    extension: None,
    project_check: None,
    setup: &[],
    optional_paths: &[],
    layouts: &[],
    fails_on_output: false,
};

pub(super) const RUFF: Tool = Tool {
    name: "ruff",
    allow: None,
    source: RUFF_SOURCE,
    globs: GLOBS,
    excludes: &[],
    scope: Scope::Files,
    prefix: "",
    check: &["ruff", "check", "--no-fix", CONFIG],
    fix: Some(&["ruff", "check", "--fix", CONFIG]),
    config: Some(RUFF_CONFIG),
    others: RUFF_OTHERS,
    rule_keys: &[
        "lint.flake8-tidy-imports.banned-api",
        "lint.flake8-import-conventions.banned-from",
    ],
    extension: None,
    project_check: None,
    setup: &[],
    optional_paths: &[],
    layouts: &[],
    fails_on_output: false,
};

/// ty is a 0.0.x release: its rules and its output can change between versions.
pub(super) const TY: Tool = Tool {
    name: "ty",
    allow: None,
    source: Source::Managed {
        package: "ty",
        version: "0.0.101",
        runtime: &[],
    },
    globs: GLOBS,
    excludes: &[],
    scope: Scope::Directory {
        markers: Markers::FileName("pyproject.toml"),
    },
    prefix: "",
    check: &["ty", "check", "--python", ".venv", "--no-progress", CONFIG],
    fix: None,
    config: Some(Config {
        content: include_str!("../configs/ty.repoctl.toml"),
        path: "ty.toml",
        pass: ConfigPass::Flag("--config-file"),
    }),
    others: &["ty.toml", "pyproject.toml:tool.ty"],
    rule_keys: &[],
    extension: None,
    project_check: None,
    setup: &[Setup {
        path: ".venv",
        hint: "Create the virtual environment of the project, such as with `uv sync`.",
    }],
    optional_paths: &[],
    layouts: &[],
    fails_on_output: false,
};

pub(super) const VULTURE: Tool = Tool {
    name: "vulture",
    allow: None,
    source: Source::Managed {
        package: "pipx:vulture",
        version: "2.16",
        runtime: &[UV],
    },
    globs: GLOBS,
    excludes: &[],
    scope: Scope::Whole,
    prefix: "",
    check: &["vulture", CONFIG],
    fix: None,
    config: Some(Config {
        content: include_str!("../configs/vulture.repoctl.toml"),
        path: "vulture.toml",
        pass: ConfigPass::Flag("--config"),
    }),
    others: &["vulture.toml", "pyproject.toml:tool.vulture"],
    rule_keys: &[],
    extension: None,
    project_check: None,
    setup: &[],
    optional_paths: &[],
    layouts: &[],
    fails_on_output: false,
};

/// deptry gives wrong results without the project environment, and it has no option for
/// the interpreter. `uv run` makes the environment from `uv.lock`, and `--with` adds deptry
/// to it for this run only.
pub(super) const DEPTRY: Tool = Tool {
    name: "deptry",
    allow: Some(AllowSupport::Deptry),
    source: Source::Project {
        toolchain: "uv",
        install_hint: UV_PIN,
        version: &[
            "uv",
            "run",
            "--locked",
            "--with",
            concat!("deptry==", deptry_version!()),
            "deptry",
            "--version",
        ],
        pinned: &[Package {
            name: "pipx:deptry",
            version: deptry_version!(),
        }],
    },
    globs: &["**/*.py", "**/*.pyi", "**/pyproject.toml", "**/uv.lock"],
    excludes: &[],
    scope: Scope::Directory {
        markers: Markers::FileName("pyproject.toml"),
    },
    prefix: "",
    check: &[
        "uv",
        "run",
        "--locked",
        "--with",
        concat!("deptry==", deptry_version!()),
        "deptry",
        "--no-ansi",
        ".",
    ],
    fix: None,
    config: None,
    others: &["pyproject.toml:tool.deptry"],
    rule_keys: &[],
    extension: None,
    project_check: None,
    setup: &[Setup {
        path: "uv.lock",
        hint: "Run `uv lock`.",
    }],
    optional_paths: &["src"],
    layouts: &[],
    fails_on_output: false,
};
