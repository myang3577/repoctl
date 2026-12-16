//! The Rust tools through the real tools. A project needs the Rust pin in `mise.toml`.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::common::{
    RUST_PIN, TestResult, check, check_cannot_run, fix_output, fixed, repository, settled, text,
    write,
};

/// The lint levels of repoctl, as the `[lints]` or `[workspace.lints]` tables.
fn lints(prefix: &str) -> String {
    include_str!("../../../src/lints/cargo-lints.toml")
        .replace("[rust]", &format!("[{prefix}.rust]"))
        .replace("[clippy]", &format!("[{prefix}.clippy]"))
}

const MAIN: &str = "//! A demo.\nfn main() {}\n";
const LIBRARY: &str = "//! A library.\n\n/// Does nothing.\npub fn run() {}\n";

fn package(name: &str, license: &str, extra: &str) -> String {
    format!(
        "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\nlicense = \
         \"{license}\"\n\n{extra}"
    )
}

/// Writes the lock file with `cargo generate-lockfile`, so that `--locked` works.
fn lock(root: &Path) -> TestResult {
    let output = Command::new("mise")
        .args(["x", "--", "cargo", "generate-lockfile", "--offline"])
        .current_dir(root)
        .env("MISE_TRUSTED_CONFIG_PATHS", std::env::temp_dir())
        .output()?;
    assert!(output.status.success(), "{}", text(&output.stderr));
    Ok(())
}

/// A standalone package with the lints of repoctl, and a lock file.
pub(crate) fn standalone() -> Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    let manifest = package("demo", "MIT", &lints("lints"));
    let dir = repository(&[
        (".gitignore", "/target\n"),
        ("mise.toml", RUST_PIN),
        ("Cargo.toml", &manifest),
        ("src/main.rs", MAIN),
    ])?;
    lock(dir.path())?;
    Ok(dir)
}

/// A workspace with the lints of repoctl and the members `app` and `helper`, and a lock
/// file. `app` and `helper` have the license MIT and the end of their manifest as given.
fn workspace(app: &str, helper: &str) -> Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    let root = format!(
        "[workspace]\nresolver = \"3\"\nmembers = [\"crates/*\"]\n\n{}",
        lints("workspace.lints")
    );
    let dir = repository(&[
        (".gitignore", "/target\n"),
        ("mise.toml", RUST_PIN),
        ("Cargo.toml", &root),
        ("crates/app/Cargo.toml", &package("app", "MIT", app)),
        ("crates/app/src/main.rs", MAIN),
        (
            "crates/helper/Cargo.toml",
            &package("helper", "MIT", helper),
        ),
        ("crates/helper/src/lib.rs", LIBRARY),
    ])?;
    lock(dir.path())?;
    Ok(dir)
}

const MEMBER_LINTS: &str = "[lints]\nworkspace = true\n";

/// A dependency of `app` on `helper`.
const DEPENDENCY: &str = "[dependencies]\nhelper = { path = \"../helper\", version = \"0.1.0\" }\n";

#[test]
fn a_project_without_a_rust_pin_exits_two_with_the_hint() -> TestResult {
    let dir = repository(&[("a.rs", "fn a() {}\n")])?;
    let error = check_cannot_run(dir.path())?;
    assert!(error.contains("does not pin `rust`"), "{error}");
    assert!(error.contains("components = \"clippy,rustfmt\""), "{error}");
    Ok(())
}

#[test]
fn rustfmt_parses_edition_2024_and_reports_a_diff() -> TestResult {
    let dir = settled(&[("mise.toml", RUST_PIN), ("a.rs", "fn a() {}\n")])?;
    let config = fs::read_to_string(dir.path().join("rustfmt.toml"))?;
    assert!(config.contains("edition = \"2024\""), "{config}");
    // A let chain is valid in edition 2024 only.
    let source = "fn a(x: Option<u32>) -> bool {\n    if let Some(y) = x && y > 1 { true } else { false }\n}\n";
    write(dir.path(), &[("a.rs", source)])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("== rustfmt (1 files)\nDiff in"), "{out}");
    fixed(dir.path())?;
    let formatted = fs::read_to_string(dir.path().join("a.rs"))?;
    assert!(formatted.contains("    && y > 1\n"), "{formatted}");
    Ok(())
}

#[test]
fn a_nested_rustfmt_config_fails_the_check_and_does_not_change_the_result() -> TestResult {
    let dir = settled(&[("mise.toml", RUST_PIN), ("a.rs", "fn a() {}\n")])?;
    let source = "fn b(first: u32, second: u32) -> u32 {\n    first + second\n}\n";
    write(
        dir.path(),
        &[
            ("sub/rustfmt.toml", "max_width = 20\n"),
            ("sub/b.rs", source),
        ],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(
        out.contains("sub/rustfmt.toml is a config file of rustfmt."),
        "{out}"
    );
    assert!(
        !out.contains("== rustfmt (2 files)\nDiff"),
        "the nested file must not apply: {out}"
    );
    Ok(())
}

#[test]
fn clippy_reports_a_warning_as_an_error_under_its_directory_header() -> TestResult {
    let dir = standalone()?;
    fixed(dir.path())?;
    let source = "//! A demo.\nfn main() {\n    let values: Vec<u32> = Vec::new();\n    let _ = values.len() == 0;\n}\n";
    write(dir.path(), &[("src/main.rs", source)])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("== clippy (.)\n"), "{out}");
    assert!(out.contains("len_zero"), "{out}");
    assert!(out.contains("clippy: failed\n"), "{out}");
    Ok(())
}

#[test]
fn a_package_without_the_lints_fails_under_repoctl() -> TestResult {
    let dir = standalone()?;
    let manifest = package("demo", "MIT", "[lints.rust]\nunsafe_code = \"warn\"\n");
    write(dir.path(), &[("Cargo.toml", &manifest)])?;
    let (code, out) = fix_output(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("== repoctl\n"), "{out}");
    assert!(
        out.contains("[lints.rust] `unsafe_code` is \"warn\". It must be \"forbid\" or higher."),
        "{out}"
    );
    assert!(
        out.contains("[lints.clippy] `unwrap_used` is missing. Add `unwrap_used = \"deny\"`."),
        "{out}"
    );
    Ok(())
}

#[test]
fn a_workspace_member_without_workspace_lints_fails_under_repoctl() -> TestResult {
    let dir = workspace(MEMBER_LINTS, "")?;
    let (code, out) = fix_output(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    let problem = "Cargo.toml: the workspace member needs `[lints]` with `workspace = true`.";
    assert!(out.contains(problem), "{out}");
    assert_eq!(out.matches(problem).count(), 1, "{out}");
    assert!(out.contains("helper"), "{out}");
    Ok(())
}

#[test]
fn a_nested_clippy_config_fails_the_check_and_does_not_change_the_result() -> TestResult {
    let source = "//! A demo.\nfn main() {\n    two(1, 2);\n}\n\nfn two(first: u32, second: u32) -> u32 {\n    first + second\n}\n";
    let dir = workspace(MEMBER_LINTS, MEMBER_LINTS)?;
    write(
        dir.path(),
        &[
            (
                "crates/app/clippy.toml",
                "too-many-arguments-threshold = 1\n",
            ),
            ("crates/app/src/main.rs", source),
        ],
    )?;
    let (code, out) = fix_output(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    assert!(
        out.contains("crates/app/clippy.toml is a config file of clippy."),
        "{out}"
    );
    assert!(
        !out.contains("too_many_arguments"),
        "the nested file must not apply: {out}"
    );
    assert!(out.contains("clippy: passed\n"), "{out}");
    Ok(())
}

#[test]
fn cargo_machete_reports_an_unused_dependency() -> TestResult {
    let app = format!("{MEMBER_LINTS}\n{DEPENDENCY}");
    let dir = workspace(&app, MEMBER_LINTS)?;
    // No `fix`: it would remove the dependency.
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("== cargo-machete (.)\n"), "{out}");
    assert!(out.contains("helper"), "{out}");
    Ok(())
}

#[test]
fn cargo_deny_reports_a_license_and_the_exception_allows_it() -> TestResult {
    let app = format!("{MEMBER_LINTS}\n{DEPENDENCY}");
    let dir = workspace(&app, MEMBER_LINTS)?;
    let used = "//! A demo.\nfn main() {\n    helper::run();\n}\n";
    let helper = package("helper", "GPL-3.0-only", MEMBER_LINTS);
    write(
        dir.path(),
        &[
            ("crates/app/src/main.rs", used),
            ("crates/helper/Cargo.toml", &helper),
        ],
    )?;
    lock(dir.path())?;
    let (code, out) = fix_output(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("== cargo-deny (.)\n"), "{out}");
    assert!(out.contains("GPL-3.0-only"), "{out}");
    let exception = "[[licenses]]\nlicense = \"GPL-3.0-only\"\nreason = \"A test license\"\n";
    write(dir.path(), &[("repoctl.toml", exception)])?;
    fixed(dir.path())?;
    assert!(fs::read_to_string(dir.path().join("deny.toml"))?.contains("\"GPL-3.0-only\""));
    Ok(())
}

/// A standalone package that depends on one crates.io crate, with a lock file written by
/// hand. `cargo generate-lockfile` does not select a yanked version.
fn registry_dependency(
    name: &str,
    version: &str,
    checksum: &str,
) -> Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    let manifest = package(
        "demo",
        "MIT",
        &format!(
            "{}\n[dependencies]\n{name} = \"={version}\"\n",
            lints("lints")
        ),
    );
    let lock = format!(
        "version = 4\n\n[[package]]\nname = \"{name}\"\nversion = \"{version}\"\nsource = \
         \"registry+https://github.com/rust-lang/crates.io-index\"\nchecksum = \"{checksum}\"\n\n\
         [[package]]\nname = \"demo\"\nversion = \"0.1.0\"\ndependencies = [\n \"{name}\",\n]\n"
    );
    // The use keeps the dependency: `repoctl fix` removes an unused one.
    let main = format!(
        "//! A demo.\nuse {} as _;\nfn main() {{}}\n",
        name.replace('-', "_")
    );
    let dir = repository(&[
        (".gitignore", "/target\n"),
        ("mise.toml", RUST_PIN),
        ("Cargo.toml", &manifest),
        ("Cargo.lock", &lock),
        ("src/main.rs", &main),
    ])?;
    Ok(dir)
}

#[test]
fn cargo_deny_reports_a_vulnerable_crate() -> TestResult {
    let checksum = "1a55ca5f3b68e41c979bf8c46a6f1da892ca4db8f94023ce0bd32407573b1ac0";
    let dir = registry_dependency("smallvec", "1.6.0", checksum)?;
    let (code, out) = fix_output(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("RUSTSEC-2021-0003"), "{out}");
    assert!(out.contains("cargo-deny: failed\n"), "{out}");
    assert!(!out.contains("osv-scanner"), "{out}");
    Ok(())
}

#[test]
fn an_advisories_ignore_rule_lets_cargo_deny_accept_one_named_advisory() -> TestResult {
    let checksum = "1a55ca5f3b68e41c979bf8c46a6f1da892ca4db8f94023ce0bd32407573b1ac0";
    let dir = registry_dependency("smallvec", "1.6.0", checksum)?;
    let rules = "[[rules]]\ntool = \"cargo-deny\"\nkey = \"advisories.ignore\"\nvalue = [{ id = \"RUSTSEC-2021-0003\", reason = \"The test accepts this advisory.\" }]\nreason = \"The test needs one named advisory exception.\"\n";
    write(dir.path(), &[("repoctl.toml", rules)])?;
    let (code, out) = fix_output(dir.path())?;
    assert_eq!(code, Some(0), "{out}");
    assert!(!out.contains("RUSTSEC-2021-0003"), "{out}");
    assert!(!out.contains("cargo-deny: failed"), "{out}");
    Ok(())
}

#[test]
fn cargo_deny_reports_a_yanked_crate() -> TestResult {
    let checksum = "9aeec81361cbe5564f44e79538fc112002f70a448966f9160591c2bd5706dfad";
    let dir = registry_dependency("cfg-if", "1.0.2", checksum)?;
    let (code, out) = fix_output(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("detected yanked crate"), "{out}");
    assert!(out.contains("cargo-deny: failed\n"), "{out}");
    Ok(())
}
