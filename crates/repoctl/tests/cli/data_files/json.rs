//! oxfmt and Biome on JSON.

use std::fs;

use crate::common::{TestResult, check, fixed, repoctl, settled, text, write};

const CLEAN: &str = "{ \"a\": 1 }\n";

#[test]
fn oxfmt_and_biome_are_selected_for_json() -> TestResult {
    let dir = settled(&[("a.json", CLEAN), ("b.jsonc", CLEAN)])?;
    let selected = text(&repoctl(dir.path(), &["tools"])?.stdout);
    assert!(selected.contains("oxfmt: 0.78.0, 2 files"), "{selected}");
    assert!(selected.contains("biome: 2.5.15, 2 files"), "{selected}");
    assert!(selected.contains("JSON: lint: biome\n"), "{selected}");
    assert!(
        selected.contains("JSON: type check: not covered ("),
        "{selected}"
    );
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(0), "{out}");
    Ok(())
}

#[test]
fn fix_formats_json_without_a_trailing_comma_in_jsonc() -> TestResult {
    let dir = settled(&[("a.json", CLEAN)])?;
    let long = format!("{{\"a\": \"{}\", \"b\": 1}}\n", "x".repeat(100));
    write(dir.path(), &[("a.json", "{\"a\":1}\n"), ("b.jsonc", &long)])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("== oxfmt (2 files)\n"), "{out}");
    fixed(dir.path())?;
    assert_eq!(fs::read_to_string(dir.path().join("a.json"))?, CLEAN);
    let jsonc = fs::read_to_string(dir.path().join("b.jsonc"))?;
    assert!(jsonc.ends_with("\"b\": 1\n}\n"), "{jsonc}");
    Ok(())
}

#[test]
fn biome_reports_a_duplicate_key_and_a_comment_in_plain_json() -> TestResult {
    let dir = settled(&[("a.json", CLEAN)])?;
    write(
        dir.path(),
        &[
            ("a.json", "{ \"a\": 1, \"a\": 2 }\n"),
            ("b.json", "{\n  // c\n  \"a\": 1\n}\n"),
        ],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("noDuplicateObjectKeys"), "{out}");
    assert!(out.contains("b.json"), "{out}");
    assert!(out.contains("biome: failed\n"), "{out}");
    Ok(())
}

#[test]
fn a_comment_in_a_known_jsonc_file_is_valid() -> TestResult {
    let dir = settled(&[(".vscode/settings.json", "{\n  // c\n  \"a\": 1\n}\n")])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(0), "{out}");
    Ok(())
}

#[test]
fn fix_removes_the_biome_config_when_no_json_file_is_left() -> TestResult {
    let dir = settled(&[("a.json", CLEAN), ("b.md", "# B\n")])?;
    assert!(dir.path().join("biome.json").exists());
    fs::remove_file(dir.path().join("a.json"))?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    assert!(
        out.contains("biome.json is a generated file of biome, but repoctl does not select"),
        "{out}"
    );
    fixed(dir.path())?;
    assert!(!dir.path().join("biome.json").exists());
    assert!(dir.path().join(".oxfmtrc.jsonc").exists());
    Ok(())
}
