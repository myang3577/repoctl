//! The `[[rules]]` exception lists: `bans.skip` and `advisories.ignore` of cargo-deny, and
//! `IgnoredVulns` of osv-scanner.

use super::{Exceptions, Rule, validate};

/// The validation error of one rule of `tool` whose value is `key = <value>`, if any.
fn check(tool: &str, rule_key: &str, value_key: &str, text: &str) -> Option<String> {
    let table: toml::Table = text.parse().unwrap_or_default();
    let exceptions = Exceptions {
        rules: vec![Rule {
            tool: tool.to_owned(),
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
    assert_eq!(check("cargo-deny", "bans.skip", "skip", good), None);
    for bad in [
        "skip = \"syn\"",
        "skip = [\"syn\"]",
        "skip = [{ crate = \"syn\" }]",
        "skip = [{ reason = \"x\" }]",
        "skip = [{ crate = \" \", reason = \"x\" }]",
    ] {
        let text = check("cargo-deny", "bans.skip", "skip", bad).unwrap_or_default();
        assert!(text.contains("array of tables"), "{bad}: {text}");
    }
}

#[test]
fn an_ignored_advisory_needs_a_table_with_an_id_and_a_reason() {
    for (tool, key) in [
        ("cargo-deny", "advisories.ignore"),
        ("osv-scanner", "IgnoredVulns"),
    ] {
        let good = "ignore = [{ id = \"RUSTSEC-2026-0192\", reason = \"Needed by gpui.\" }]";
        assert_eq!(check(tool, key, "ignore", good), None);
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
            let text = check(tool, key, "ignore", bad).unwrap_or_default();
            assert!(
                text.contains("array of tables, each with a non-empty `id` and `reason`"),
                "{bad}: {text}"
            );
        }
    }
}

#[test]
fn an_ignored_osv_advisory_has_no_unknown_key_and_a_date() {
    let entry = |rest: &str| {
        let text = format!("ignore = [{{ id = \"GHSA-1\", reason = \"x\", {rest} }}]");
        check("osv-scanner", "IgnoredVulns", "ignore", &text)
    };
    assert_eq!(entry("effectiveUntil = 2027-03-01"), None);
    for bad in [
        "ID = \"GHSA-2\"",
        "ignoreUntil = 2027-03-01",
        "effectiveUntil = \"2027-03-01\"",
    ] {
        let text = entry(bad).unwrap_or_default();
        assert!(
            text.contains("an entry can have only `id`"),
            "{bad}: {text}"
        );
    }
}
