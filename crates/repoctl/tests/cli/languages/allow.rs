//! The `[[allow]]` exception kind, through the real oxlint.
//! The tests need the network for one shared package install.

use super::library_profiles::run;
use crate::common::TestResult;

const LOGGER: &str =
    "export function logError(message: string): void {\n  console.error(message);\n}\n";
const OTHER: &str = "export function trace(message: string): void {\n  console.log(message);\n}\n";
const ALLOW: &str = "[[allow]]\ntool = \"oxlint\"\nrule = \"eslint/no-console\"\npath = \
                     \"src/logger.ts\"\nreason = \"The log sink\"\n";

/// The report of oxlint for a project with `files`, without the reports of the other tools.
fn oxlint(files: &[(&str, &str)]) -> Result<String, Box<dyn std::error::Error>> {
    let out = run(files, &[])?;
    let rest = out.split("== oxlint").nth(1).unwrap_or_default();
    Ok(rest.split("\n== ").next().unwrap_or_default().to_owned())
}

const MIXED: &str = "export function logError(message: string): void {\n  console.error(message);\n  \
                     const total = Function(\"return 1\")();\n  console.error(total);\n}\n";

#[test]
fn an_allow_turns_one_rule_off_in_one_file_only() -> TestResult {
    let files = [("src/logger.ts", LOGGER), ("src/other.ts", OTHER)];
    let without = oxlint(&files)?;
    assert!(without.contains("src/logger.ts:2:3"), "{without}");
    assert!(without.contains("src/other.ts:2:3"), "{without}");

    let mut with = files.to_vec();
    with.push(("repoctl.toml", ALLOW));
    let report = oxlint(&with)?;
    assert!(!report.contains("src/logger.ts"), "{report}");
    assert!(report.contains("src/other.ts:2:3"), "{report}");
    assert!(report.contains("eslint(no-console)"), "{report}");
    Ok(())
}

#[test]
fn an_allow_keeps_the_other_rules_in_the_file() -> TestResult {
    let report = oxlint(&[("src/logger.ts", MIXED), ("repoctl.toml", ALLOW)])?;
    assert!(report.contains("src/logger.ts:3:17"), "{report}");
    assert!(report.contains("no-new-func"), "{report}");
    assert!(!report.contains("no-console"), "{report}");
    Ok(())
}
