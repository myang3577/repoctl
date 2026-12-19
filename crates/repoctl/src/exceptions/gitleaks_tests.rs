//! The `[[rules]]` value of gitleaks: `allowlists`.

use std::path::PathBuf;

use super::{Exceptions, Rule, validate};

/// The validation error of one gitleaks `allowlists` rule with `value`, if any. The
/// repository has the files `data/a.json` and `data/gen.json`. `.gitattributes` marks
/// `data/gen.json` as generated, so the tools do not check it, but gitleaks scans it.
fn check(value: &str) -> Option<String> {
    let table: toml::Table = format!("value = {value}").parse().unwrap_or_default();
    let exceptions = Exceptions {
        rules: vec![Rule {
            tool: "gitleaks".to_owned(),
            key: "allowlists".to_owned(),
            value: table.get("value").cloned().unwrap_or(toml::Value::from(0)),
            files: None,
        }],
        ..Exceptions::default()
    };
    validate(
        &exceptions,
        crate::tools::TOOLS,
        &[PathBuf::from("data/a.json")],
        &[PathBuf::from("data/a.json"), PathBuf::from("data/gen.json")],
    )
    .err()
    .map(|fatal| fatal.to_string())
}

#[test]
fn an_entry_with_paths_secrets_and_a_reason_is_valid() {
    let good = "[{ paths = [\"data/a.json\"], secrets = [\"x\"], reason = \"Generated id.\" }]";
    assert_eq!(check(good), None);
    let with_rules = "[{ paths = [\"data/a.json\"], secrets = [\"x\"], rules = [\"generic-api-key\"], \
                      reason = \"Generated id.\" }]";
    assert_eq!(check(with_rules), None);
}

#[test]
fn an_entry_without_paths_secrets_or_a_reason_is_rejected() {
    for (bad, expected) in [
        ("\"x\"", "non-empty array of tables"),
        ("[]", "non-empty array of tables"),
        ("[\"x\"]", "entry 1: must be a table"),
        (
            "[{ secrets = [\"x\"], reason = \"r\" }]",
            "`paths` must be a non-empty array",
        ),
        (
            "[{ paths = [], secrets = [\"x\"], reason = \"r\" }]",
            "`paths` must be a non-empty array",
        ),
        (
            "[{ paths = [\"data/a.json\"], reason = \"r\" }]",
            "`secrets` must be a non-empty array",
        ),
        (
            "[{ paths = [\"data/a.json\"], secrets = [\" \"], reason = \"r\" }]",
            "`secrets` must be a non-empty array",
        ),
        (
            "[{ paths = [\"data/a.json\"], secrets = [\"x\"] }]",
            "missing or empty `reason`",
        ),
        (
            "[{ paths = [\"data/a.json\"], secrets = [\"x\"], reason = \" \" }]",
            "missing or empty `reason`",
        ),
        (
            "[{ paths = [\"data/a.json\"], secrets = [\"x\"], rules = [], reason = \"r\" }]",
            "`rules` must be a non-empty array",
        ),
        (
            "[{ paths = [\"data/a.json\"], secrets = [\"x\"], regexes = [\".*\"], reason = \"r\" }]",
            "unknown key `regexes`",
        ),
    ] {
        let text = check(bad).unwrap_or_default();
        assert!(
            text.starts_with("repoctl.toml: [[rules]] gitleaks allowlists: "),
            "{bad}: {text}"
        );
        assert!(text.contains(expected), "{bad}: {text}");
    }
}

#[test]
fn a_generated_file_is_a_valid_path() {
    let value = "[{ paths = [\"data/gen.json\"], secrets = [\"x\"], reason = \"r\" }]";
    assert_eq!(check(value), None);
}

#[test]
fn a_path_must_name_one_file_of_the_repository() {
    for (path, expected) in [
        ("data/", "is a directory"),
        ("data", "is a directory"),
        ("data/*.json", "is a glob"),
        ("data/a.[j]son", "is a glob"),
        (
            "data/b.json",
            "is not a regular tracked file or an untracked file that Git does not ignore",
        ),
        (
            "/data/a.json",
            "is not a regular tracked file or an untracked file that Git does not ignore",
        ),
    ] {
        let value = format!("[{{ paths = [\"{path}\"], secrets = [\"x\"], reason = \"r\" }}]");
        let text = check(&value).unwrap_or_default();
        assert!(
            text.contains(&format!("entry 1: `{path}` {expected}")),
            "{path}: {text}"
        );
    }
}
