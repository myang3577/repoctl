//! typos, gitleaks, jscpd, and lychee, each through the real tool.

use super::common::{RUST_PIN, TestResult, check, git, repoctl, settled, text, write};

const CLEAN: &str = "# Title\n\nA short clean text.\n";
const TYPO: &str = "# Title\n\nThis word is a recieve typo.\n";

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
    write(dir.path(), &[("a.md", TYPO)])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("== typos (1 files)\n"), "{out}");
    assert!(out.contains("`recieve` should be `receive`"), "{out}");
    assert!(out.contains("typos: failed\n"), "{out}");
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
                "[default.extend-words]\nrecieve = \"recieve\"\n",
            ),
            ("sub/b.md", TYPO),
        ],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(
        out.contains("== repoctl\nsub/_typos.toml is a config file of typos."),
        "{out}"
    );
    assert!(out.contains("`recieve` should be `receive`"), "{out}");
    Ok(())
}

#[test]
fn a_word_exception_is_in_the_generated_config_and_typos_accepts_the_word() -> TestResult {
    let words = "[[words]]\nword = \"dota\"\nreason = \"Game name\"\n\n[[words]]\nword = \
                 \"DA_HerosEntrance18\"\nreason = \"Source ID\"\n";
    let dir = settled(&[
        ("repoctl.toml", words),
        ("a.md", "# Title\n\nThe dota game and DA_HerosEntrance18.\n"),
    ])?;
    let config = std::fs::read_to_string(dir.path().join("typos.toml"))?;
    assert!(config.contains("[default.extend-words]"), "{config}");
    assert!(config.contains("DA_HerosEntrance18"), "{config}");
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(0), "{out}");
    assert!(!out.contains("== typos"), "{out}");
    Ok(())
}

#[test]
fn a_word_that_has_no_exception_is_a_misspelling() -> TestResult {
    let dir = settled(&[("a.md", CLEAN)])?;
    write(dir.path(), &[("a.md", "# Title\n\nThe dota game.\n")])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("`dota` should be `data`"), "{out}");
    Ok(())
}

#[test]
fn gitleaks_reports_a_secret_for_one_file() -> TestResult {
    let dir = settled(&[("a.md", CLEAN)])?;
    let secret = "token = \"ghp_a8Kd93Lm2Xq7Zr4Tb6Yw1Vn5Cj0Pf3Hs9Ue\"\n";
    write(dir.path(), &[("secret.txt", secret)])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("== gitleaks (1 files)\nFinding:"), "{out}");
    assert!(out.contains("File:        secret.txt\n"), "{out}");
    let leak = out.split("== gitleaks").nth(1).unwrap_or_default();
    assert!(leak.contains("Secret:      REDACTED"), "{out}");
    assert!(!leak.contains("ghp_a8Kd"), "{out}");
    assert!(out.contains("gitleaks: failed\n"), "{out}");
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
    git(dir.path(), &["add", "."])?;
    git(
        dir.path(),
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "commit",
            "-q",
            "-m",
            "a",
        ],
    )?;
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
