//! Known Git sources stay subject to the source policy, a `bans.skip` rule names one
//! duplicate, and an `advisories.ignore` rule names one advisory, through real cargo-deny.

use std::fs;
use std::path::Path;
use std::process::Command;

use super::common::{
    TestResult, check_cannot_run, commit_all, fixed, git, repoctl, repository, text, write,
};

type DirectoryResult = Result<tempfile::TempDir, Box<dyn std::error::Error>>;

fn git_source() -> DirectoryResult {
    let source = repository(&[
        (
            "Cargo.toml",
            "[package]\nname = \"helper\"\nversion = \"0.1.0\"\nedition = \"2024\"\nlicense = \"MIT\"\n",
        ),
        (
            "src/lib.rs",
            "//! A helper.\n\n/// Does nothing.\npub fn run() {}\n",
        ),
    ])?;
    commit_all(source.path())?;
    git(source.path(), &["branch", "-M", "fixture-branch"])?;
    git(source.path(), &["tag", "fixture-tag"])?;
    Ok(source)
}

fn git_url(source: &Path) -> String {
    let path = source
        .to_string_lossy()
        .replace('\\', "/")
        .replace('%', "%25")
        .replace('#', "%23")
        .replace('?', "%3F")
        .replace(' ', "%20");
    format!("file:///{}", path.trim_start_matches('/'))
}

fn revision(source: &Path) -> Result<String, Box<dyn std::error::Error>> {
    let output = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(source)
        .output()?;
    assert!(output.status.success(), "{}", text(&output.stderr));
    Ok(text(&output.stdout).trim().to_owned())
}

fn project(source: &Path, specifier: &str, allowed: bool) -> DirectoryResult {
    let dir = super::languages::rust::standalone()?;
    let url = toml::Value::String(git_url(source)).to_string();
    let original = fs::read_to_string(dir.path().join("Cargo.toml"))?;
    let extra = if specifier.is_empty() {
        String::new()
    } else {
        format!(", {specifier}")
    };
    let manifest = format!(
        "{original}\n[dependencies]\nhelper = {{ version = \"0.1.0\", git = {url}{extra} }}\n"
    );
    write(
        dir.path(),
        &[
            ("Cargo.toml", &manifest),
            (
                "src/main.rs",
                "//! A demo.\nfn main() {\n    helper::run();\n}\n",
            ),
        ],
    )?;
    if allowed {
        let rules = format!(
            "[[rules]]\ntool = \"cargo-deny\"\nkey = \"sources.allow-git\"\nvalue = [{url}]\nreason = \"The test owns this local Git source.\"\n"
        );
        write(dir.path(), &[("repoctl.toml", &rules)])?;
    }
    let output = Command::new("mise")
        .args(["x", "--", "cargo", "generate-lockfile"])
        .current_dir(dir.path())
        .env("MISE_TRUSTED_CONFIG_PATHS", std::env::temp_dir())
        .output()?;
    assert!(output.status.success(), "{}", text(&output.stderr));
    Ok(dir)
}

fn pinned_project(
    allowed: bool,
) -> Result<(tempfile::TempDir, tempfile::TempDir), Box<dyn std::error::Error>> {
    let source = git_source()?;
    let specifier = format!("rev = {:?}", revision(source.path())?);
    let dir = project(source.path(), &specifier, allowed)?;
    Ok((source, dir))
}

#[test]
fn known_git_sources_accept_full_revision_pins_without_relaxing_denies() -> TestResult {
    let (source, dir) = pinned_project(true)?;
    fixed(dir.path())?;
    let config: toml::Table = fs::read_to_string(dir.path().join("deny.toml"))?.parse()?;
    let sources = &config["sources"];
    assert_eq!(sources["unknown-git"].as_str(), Some("deny"));
    assert_eq!(sources["unknown-registry"].as_str(), Some("deny"));
    assert_eq!(sources["required-git-spec"].as_str(), Some("rev"));
    assert_eq!(
        sources["allow-git"][0].as_str(),
        Some(git_url(source.path()).as_str())
    );
    Ok(())
}

#[test]
fn an_unregistered_git_source_is_still_denied() -> TestResult {
    let (_source, dir) = pinned_project(false)?;
    let output = repoctl(dir.path(), &["fix"])?;
    let out = text(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{out}");
    assert!(out.contains("cargo-deny: failed"), "{out}");
    assert!(out.contains("source-not-allowed"), "{out}");
    Ok(())
}

#[test]
fn known_git_sources_still_reject_missing_branch_and_tag_specifiers() -> TestResult {
    let source = git_source()?;
    for specifier in ["", "branch = \"fixture-branch\"", "tag = \"fixture-tag\""] {
        let dir = project(source.path(), specifier, true)?;
        let output = repoctl(dir.path(), &["fix"])?;
        let out = text(&output.stdout);
        assert_eq!(output.status.code(), Some(1), "{specifier}: {out}");
        assert!(out.contains("cargo-deny: failed"), "{specifier}: {out}");
        assert!(
            out.contains("git-source-underspecified"),
            "{specifier}: {out}"
        );
    }
    Ok(())
}

#[test]
fn source_rule_exceptions_cannot_relax_denies_or_revision_requirements() -> TestResult {
    let dir = super::languages::rust::standalone()?;
    for key in [
        "unknown-git",
        "unknown-registry",
        "required-git-spec",
        "allow-org.github",
    ] {
        let rules = format!(
            "[[rules]]\ntool = \"cargo-deny\"\nkey = \"sources.{key}\"\nvalue = \"allow\"\nreason = \"Attempt to relax the shared source policy.\"\n"
        );
        write(dir.path(), &[("repoctl.toml", &rules)])?;
        let error = check_cannot_run(dir.path())?;
        assert!(
            error.contains("this key is not allowed for cargo-deny"),
            "{error}"
        );
    }
    Ok(())
}

#[test]
fn a_bans_skip_rule_names_one_crate_version_and_keeps_duplicates_denied() -> TestResult {
    let dir = super::languages::rust::standalone()?;
    let rules = "[[rules]]\ntool = \"cargo-deny\"\nkey = \"bans.skip\"\nvalue = [{ crate = \"demo@0.1.0\", reason = \"The test owns this crate.\" }]\nreason = \"The test needs one named duplicate.\"\n";
    write(dir.path(), &[("repoctl.toml", rules)])?;
    fixed(dir.path())?;
    let config: toml::Table = fs::read_to_string(dir.path().join("deny.toml"))?.parse()?;
    let bans = &config["bans"];
    assert_eq!(bans["multiple-versions"].as_str(), Some("deny"));
    assert_eq!(bans["skip"][0]["crate"].as_str(), Some("demo@0.1.0"));
    assert_eq!(
        bans["skip"][0]["reason"].as_str(),
        Some("The test owns this crate.")
    );
    Ok(())
}

#[test]
fn an_advisories_ignore_rule_renders_into_deny_toml() -> TestResult {
    let dir = super::languages::rust::standalone()?;
    let rules = "[[rules]]\ntool = \"cargo-deny\"\nkey = \"advisories.ignore\"\nvalue = [{ id = \"RUSTSEC-2026-0192\", reason = \"A transitive crate is unmaintained.\" }]\nreason = \"The test needs one named advisory exception.\"\n";
    write(dir.path(), &[("repoctl.toml", rules)])?;
    fixed(dir.path())?;
    let config: toml::Table = fs::read_to_string(dir.path().join("deny.toml"))?.parse()?;
    let advisories = &config["advisories"];
    assert_eq!(advisories["yanked"].as_str(), Some("deny"));
    assert_eq!(
        advisories["ignore"][0]["id"].as_str(),
        Some("RUSTSEC-2026-0192")
    );
    assert_eq!(
        advisories["ignore"][0]["reason"].as_str(),
        Some("A transitive crate is unmaintained.")
    );
    Ok(())
}
