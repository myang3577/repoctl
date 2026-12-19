//! The gitleaks `allowlists` rules of `repoctl.toml`, through the real gitleaks.

use super::common::{TestResult, check_cannot_run, fix_output, git, settled, write};

/// The secret that gitleaks finds in `ALLOWED` with the rule `generic-api-key`.
const SECRET: &str = "ghp_a8Kd93Lm2Xq7Zr4Tb6Yw1Vn5Cj0Pf3Hs9Qx";
const ALLOWED: &str = "token = \"ghp_a8Kd93Lm2Xq7Zr4Tb6Yw1Vn5Cj0Pf3Hs9Qx\"\n";
const OTHER: &str = "token = \"ghp_b8Kd93Lm2Xq7Zr4Tb6Yw1Vn5Cj0Pf3Hs9Qy\"\n";

/// One `allowlists` rule with one entry, in the form of `docs/onboarding.md`. `entry` has
/// the lines of the entry.
fn rules(entry: &str) -> String {
    format!(
        "[[rules]]\ntool = \"gitleaks\"\nkey = \"allowlists\"\nreason = \"The test has generated \
         ids.\"\n\n[[rules.value]]\n{entry}reason = \"A generated id.\"\n"
    )
}

#[test]
fn an_allowlists_rule_allows_one_secret_in_one_file_only() -> TestResult {
    let dir = settled(&[("a.md", "# Title\n\nA short clean text.\n")])?;
    let entry = format!(
        "paths = [\"data/ids.txt\"]\nsecrets = [\"{SECRET}\"]\nrules = [\"generic-api-key\"]\n"
    );
    write(
        dir.path(),
        &[
            ("repoctl.toml", &rules(&entry)),
            ("data/ids.txt", &format!("{ALLOWED}{OTHER}")),
            ("other.txt", ALLOWED),
        ],
    )?;
    git(dir.path(), &["add", "."])?;
    let (code, out) = fix_output(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    // Only the gitleaks section: the order of the tool sections can change.
    let after = out.split("== gitleaks").nth(1).unwrap_or_default();
    let leaks = after.split("\n== ").next().unwrap_or_default();
    assert_eq!(leaks.matches("Finding:").count(), 2, "{out}");
    assert!(
        leaks.contains("File:        data/ids.txt\nLine:        2\n"),
        "{out}"
    );
    assert!(leaks.contains("File:        other.txt\n"), "{out}");
    Ok(())
}

#[test]
fn an_allowlists_entry_without_paths_cannot_run() -> TestResult {
    let dir = settled(&[("a.md", "# Title\n\nA short clean text.\n")])?;
    let entry = format!("secrets = [\"{SECRET}\"]\n");
    write(dir.path(), &[("repoctl.toml", &rules(&entry))])?;
    let err = check_cannot_run(dir.path())?;
    assert!(
        err.contains(
            "repoctl.toml: [[rules]] gitleaks allowlists: entry 1: `paths` must be a non-empty \
             array of non-empty strings"
        ),
        "{err}"
    );
    Ok(())
}
