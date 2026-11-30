//! oxfmt and tombi on TOML.

use std::fs;

use crate::common::{TestResult, check, fixed, repoctl, settled, text, write};

const CLEAN: &str = "a = 1\n\n[b]\nc = \"d\"\n";

#[test]
fn a_clean_file_passes() -> TestResult {
    let dir = settled(&[("a.toml", CLEAN)])?;
    let selected = text(&repoctl(dir.path(), &["tools"])?.stdout);
    assert!(selected.contains("tombi: 1.11.3, 1 files"), "{selected}");
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(0), "{out}");
    assert!(!out.contains("== tombi"), "{out}");
    Ok(())
}

#[test]
fn tombi_reports_a_duplicate_key() -> TestResult {
    let dir = settled(&[("a.toml", CLEAN)])?;
    write(dir.path(), &[("a.toml", "a = 1\na = 2\n")])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("== tombi (1 files)\n"), "{out}");
    assert!(out.contains("duplicate key"), "{out}");
    Ok(())
}

#[test]
fn tombi_checks_a_file_against_its_schema() -> TestResult {
    let dir = settled(&[("a.toml", CLEAN)])?;
    write(
        dir.path(),
        // SchemaStore has the schema of the Cloudflare Wrangler config.
        &[("sub/wrangler.toml", "name = 3\n")],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("expected a value of type String"), "{out}");
    Ok(())
}

#[test]
fn fix_formats_a_file() -> TestResult {
    let dir = settled(&[("a.toml", CLEAN)])?;
    write(dir.path(), &[("a.toml", "a   =   1\n\n[b]\nc = \"d\"\n")])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    fixed(dir.path())?;
    assert_eq!(fs::read_to_string(dir.path().join("a.toml"))?, CLEAN);
    Ok(())
}

#[test]
fn a_tombi_config_of_the_project_fails_the_check() -> TestResult {
    let dir = settled(&[("a.toml", CLEAN)])?;
    write(dir.path(), &[("tombi.toml", "[lint]\n")])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(
        out.contains("tombi.toml is a config file of tombi."),
        "{out}"
    );
    Ok(())
}
