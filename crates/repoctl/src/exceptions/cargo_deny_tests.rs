//! The `[[rules]]` values of cargo-deny: `bans.skip` and `advisories.ignore`.

use super::{Exceptions, Rule, validate};

/// The validation error of one cargo-deny rule whose value is `key = <value>`, if any.
fn check(rule_key: &str, value_key: &str, text: &str) -> Option<String> {
    let table: toml::Table = text.parse().unwrap_or_default();
    let exceptions = Exceptions {
        rules: vec![Rule {
            tool: "cargo-deny".to_owned(),
            key: rule_key.to_owned(),
            value: table[value_key].clone(),
            files: None,
        }],
        ..Exceptions::default()
    };
    validate(&exceptions, crate::tools::TOOLS, &[], &[])
        .err()
        .map(|fatal| fatal.to_string())
}

#[test]
fn bans_skip_needs_tables_with_a_crate_and_a_reason() {
    let good = "skip = [{ crate = \"syn@2.0.119\", reason = \"Needed by Tauri.\" }]";
    assert_eq!(check("bans.skip", "skip", good), None);
    for bad in [
        "skip = \"syn\"",
        "skip = [\"syn\"]",
        "skip = [{ crate = \"syn\" }]",
        "skip = [{ reason = \"x\" }]",
        "skip = [{ crate = \" \", reason = \"x\" }]",
    ] {
        let text = check("bans.skip", "skip", bad).unwrap_or_default();
        assert!(text.contains("array of tables"), "{bad}: {text}");
    }
}

#[test]
fn advisories_ignore_needs_tables_with_an_id_and_a_reason() {
    let good = "ignore = [{ id = \"RUSTSEC-2026-0192\", reason = \"Needed by gpui.\" }]";
    assert_eq!(check("advisories.ignore", "ignore", good), None);
    for bad in [
        "ignore = \"RUSTSEC-2026-0192\"",
        "ignore = [\"RUSTSEC-2026-0192\"]",
        "ignore = [{ id = \"RUSTSEC-2026-0192\" }]",
        "ignore = [{ reason = \"x\" }]",
        "ignore = [{ id = \" \", reason = \"x\" }]",
        "ignore = [{ id = \"RUSTSEC-2026-0192\", reason = \"\" }]",
        "ignore = [{ id = 1, reason = \"x\" }]",
        "ignore = [{ crate = \"syn@2.0.119\", reason = \"x\" }]",
    ] {
        let text = check("advisories.ignore", "ignore", bad).unwrap_or_default();
        assert!(
            text.contains("array of tables, each with a non-empty `id` and `reason`"),
            "{bad}: {text}"
        );
    }
}
