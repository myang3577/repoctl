//! typos, gitleaks, jscpd, and lychee, each through the real tool.

use std::path::Path;

use super::common::{RUST_PIN, TestResult, check, commit_all, git, repoctl, settled, text, write};

const CLEAN: &str = "# Title\n\nA short clean text.\n";
/// A line that gitleaks reads as a GitHub token.
const SECRET: &str = "token = \"ghp_a8Kd93Lm2Xq7Zr4Tb6Yw1Vn5Cj0Pf3Hs9Qx\"\n";
/// A word that typos reads as a misspelling. The parts are separate, so that typos finds
/// nothing in this source file.
const MISSPELLED: &str = concat!("re", "cieve");
/// A game name and a source ID that typos reads as misspellings.
const NAME: &str = concat!("do", "ta");
const SOURCE_ID: &str = concat!("DA_Her", "osEntrance18");

fn typo_text() -> String {
    format!("# Title\n\nThis word is a {MISSPELLED} typo.\n")
}

/// Two functions: enough tokens for a clone.
const FUNCTIONS: &str = "fn total(values: &[u32]) -> u32 {\n    let mut sum = 0;\n    for value in \
                         values {\n        sum += value * 2;\n        if sum > 1000 {\n            \
                         sum -= 1000;\n        }\n    }\n    sum\n}\n\nfn average(values: \
                         &[u32]) -> u32 {\n    let mut count = 0;\n    let mut total = 0;\n    \
                         for value in values {\n        count += 1;\n        total += value;\n    \
                         }\n    if count == 0 {\n        0\n    } else {\n        total / count\n    \
                         }\n}\n";

#[test]
fn typos_reports_a_misspelling_under_its_header() -> TestResult {
    let dir = settled(&[("a.md", CLEAN)])?;
    write(dir.path(), &[("a.md", &typo_text())])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("== typos (1 files)\n"), "{out}");
    assert!(
        out.contains(&format!("`{MISSPELLED}` should be `receive`")),
        "{out}"
    );
    assert!(out.contains("typos: failed\n"), "{out}");
    Ok(())
}

#[test]
fn fix_preserves_binary_bytes_and_corrects_text_spelling() -> TestResult {
    let dir = settled(&[("a.md", CLEAN)])?;
    let binary = [
        b"\x89PNG\r\n\x1a\n\0".as_slice(),
        MISSPELLED.as_bytes(),
        &[0xff],
    ]
    .concat();
    let image = dir.path().join("asset.png");
    std::fs::write(&image, &binary)?;
    write(dir.path(), &[("a.md", &typo_text())])?;

    let output = repoctl(dir.path(), &["fix"])?;
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stdout));
    assert_eq!(std::fs::read(image)?, binary);
    let corrected = std::fs::read_to_string(dir.path().join("a.md"))?;
    assert!(corrected.contains("receive"), "{corrected}");
    assert!(!corrected.contains(MISSPELLED), "{corrected}");
    Ok(())
}

#[test]
fn a_nested_typos_config_fails_the_check_and_does_not_change_the_result() -> TestResult {
    let dir = settled(&[("a.md", CLEAN)])?;
    write(
        dir.path(),
        &[
            (
                "sub/_typos.toml",
                &format!("[default.extend-words]\n{MISSPELLED} = \"{MISSPELLED}\"\n"),
            ),
            ("sub/b.md", &typo_text()),
        ],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(
        out.contains("== repoctl\nsub/_typos.toml is a config file of typos."),
        "{out}"
    );
    assert!(
        out.contains(&format!("`{MISSPELLED}` should be `receive`")),
        "{out}"
    );
    Ok(())
}

#[test]
fn a_word_exception_is_in_the_generated_config_and_typos_accepts_the_word() -> TestResult {
    let words = format!(
        "[[words]]\nword = \"{NAME}\"\nreason = \"Game name\"\n\n[[words]]\nword = \
         \"{SOURCE_ID}\"\nreason = \"Source ID\"\n"
    );
    let dir = settled(&[
        ("repoctl.toml", &words),
        (
            "a.md",
            &format!("# Title\n\nThe {NAME} game and {SOURCE_ID}.\n"),
        ),
    ])?;
    let config = std::fs::read_to_string(dir.path().join("typos.toml"))?;
    assert!(config.contains("[default.extend-words]"), "{config}");
    assert!(config.contains(SOURCE_ID), "{config}");
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(0), "{out}");
    assert!(!out.contains("== typos"), "{out}");
    Ok(())
}

#[test]
fn a_word_that_has_no_exception_is_a_misspelling() -> TestResult {
    let dir = settled(&[("a.md", CLEAN)])?;
    write(
        dir.path(),
        &[("a.md", &format!("# Title\n\nThe {NAME} game.\n"))],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains(&format!("`{NAME}` should be `data`")), "{out}");
    Ok(())
}

/// A committed, clean repository on `main` that has a bare `origin` with `origin/HEAD`.
fn with_origin() -> Result<(tempfile::TempDir, tempfile::TempDir), Box<dyn std::error::Error>> {
    let origin = tempfile::tempdir()?;
    git(origin.path(), &["init", "-q", "--bare"])?;
    let dir = settled(&[("a.md", CLEAN)])?;
    let root = dir.path();
    git(root, &["branch", "-M", "main"])?;
    commit_all(root)?;
    git(
        root,
        &["remote", "add", "origin", &origin.path().to_string_lossy()],
    )?;
    git(root, &["push", "-q", "origin", "main"])?;
    git(root, &["remote", "set-head", "origin", "main"])?;
    Ok((dir, origin))
}

/// The text of the gitleaks section of `out`.
fn leak(out: &str) -> &str {
    out.split("== gitleaks").nth(1).unwrap_or_default()
}

/// Asserts that `repoctl check` fails with a finding of the scan `scan` in `file`.
fn assert_finding(root: &Path, scan: &str, file: &str) -> TestResult {
    let (code, out) = check(root)?;
    assert_eq!(code, Some(1), "{out}");
    assert!(
        out.contains(&format!("== gitleaks ({scan})\nFinding:")),
        "{out}"
    );
    assert!(out.contains(&format!("File:        {file}\n")), "{out}");
    assert!(leak(&out).contains("Secret:      REDACTED"), "{out}");
    assert!(!leak(&out).contains("ghp_a8Kd"), "{out}");
    assert!(out.contains("gitleaks: failed\n"), "{out}");
    Ok(())
}

/// Asserts that `repoctl check` passes and runs no gitleaks scan that fails.
fn assert_no_finding(root: &Path) -> TestResult {
    let (code, out) = check(root)?;
    assert_eq!(code, Some(0), "{out}");
    assert!(!out.contains("== gitleaks"), "{out}");
    Ok(())
}

#[test]
fn a_clean_repository_passes_gitleaks() -> TestResult {
    let (dir, _origin) = with_origin()?;
    assert_no_finding(dir.path())
}

#[test]
fn gitleaks_reports_a_staged_secret_in_a_full_check() -> TestResult {
    let dir = settled(&[("a.md", CLEAN)])?;
    write(dir.path(), &[("secret.txt", SECRET)])?;
    git(dir.path(), &["add", "secret.txt"])?;
    assert_finding(dir.path(), "staged", "secret.txt")
}

#[test]
fn gitleaks_reports_an_unstaged_secret() -> TestResult {
    let (dir, _origin) = with_origin()?;
    write(dir.path(), &[("a.md", &format!("{CLEAN}\n{SECRET}"))])?;
    assert_finding(dir.path(), "unstaged", "a.md")
}

#[test]
fn gitleaks_reports_a_secret_in_a_commit_that_is_not_on_the_default_branch() -> TestResult {
    let (dir, _origin) = with_origin()?;
    git(dir.path(), &["checkout", "-q", "-b", "feature"])?;
    write(dir.path(), &[("secret.txt", SECRET)])?;
    commit_all(dir.path())?;
    assert_finding(dir.path(), "commits", "secret.txt")
}

#[test]
fn gitleaks_does_not_scan_commits_that_are_on_the_default_branch() -> TestResult {
    let (dir, _origin) = with_origin()?;
    write(dir.path(), &[("secret.txt", SECRET)])?;
    commit_all(dir.path())?;
    git(dir.path(), &["push", "-q", "origin", "main"])?;
    assert_no_finding(dir.path())
}

#[test]
fn gitleaks_scans_all_commits_when_there_is_no_remote_default_branch() -> TestResult {
    let dir = settled(&[("a.md", CLEAN), ("secret.txt", SECRET)])?;
    commit_all(dir.path())?;
    assert_finding(dir.path(), "commits", "secret.txt")
}

#[test]
fn gitleaks_does_not_scan_an_untracked_file() -> TestResult {
    let (dir, _origin) = with_origin()?;
    write(dir.path(), &[("secret.txt", SECRET)])?;
    assert_no_finding(dir.path())
}

#[test]
fn with_staged_gitleaks_scans_only_the_staged_changes() -> TestResult {
    let dir = settled(&[("a.md", CLEAN)])?;
    commit_all(dir.path())?;
    write(
        dir.path(),
        &[("staged.txt", SECRET), ("unstaged.txt", SECRET)],
    )?;
    git(dir.path(), &["add", "staged.txt"])?;
    let output = repoctl(dir.path(), &["check", "--staged"])?;
    let out = text(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{out}");
    assert!(out.contains("== gitleaks (staged)\nFinding:"), "{out}");
    assert!(out.contains("File:        staged.txt\n"), "{out}");
    assert!(!out.contains("unstaged.txt"), "{out}");
    Ok(())
}

#[test]
fn jscpd_reports_a_clone_across_two_files() -> TestResult {
    let dir = settled(&[("mise.toml", RUST_PIN), ("a.rs", FUNCTIONS)])?;
    write(dir.path(), &[("b.rs", FUNCTIONS)])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("== jscpd (2 files)\n"), "{out}");
    assert!(out.contains("Clone found (rust)"), "{out}");
    Ok(())
}

#[test]
fn with_staged_jscpd_gets_all_files_when_one_is_staged() -> TestResult {
    let dir = settled(&[("mise.toml", RUST_PIN), ("a.rs", FUNCTIONS)])?;
    commit_all(dir.path())?;
    write(dir.path(), &[("b.rs", FUNCTIONS)])?;
    git(dir.path(), &["add", "b.rs"])?;
    let output = repoctl(dir.path(), &["check", "--staged"])?;
    let out = text(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{out}");
    assert!(out.contains("== jscpd (2 files)\n"), "{out}");
    Ok(())
}

#[test]
fn lychee_reports_a_broken_fragment() -> TestResult {
    let dir = settled(&[("a.md", CLEAN)])?;
    write(
        dir.path(),
        &[("a.md", "# Title\n\nSee [the part](#missing-part).\n")],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("== lychee (1 files)\n"), "{out}");
    assert!(out.contains("missing-part"), "{out}");
    Ok(())
}
