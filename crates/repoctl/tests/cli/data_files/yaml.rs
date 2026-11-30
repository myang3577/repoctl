//! oxfmt and yamllint on YAML.

use std::fs;

use crate::common::{TestResult, check, fixed, repoctl, settled, text, write};

const CLEAN: &str = "---\na: 1\nb: { c: true }\n";

#[test]
fn a_clean_file_passes_and_the_config_is_generated() -> TestResult {
    let dir = settled(&[("a.yml", CLEAN), ("b.yaml", CLEAN)])?;
    let selected = text(&repoctl(dir.path(), &["tools"])?.stdout);
    assert!(selected.contains("yamllint: 1.38.0, 2 files"), "{selected}");
    let config = fs::read_to_string(dir.path().join(".yamllint.yml"))?;
    assert!(
        config.starts_with("# repoctl generates this file."),
        "{config}"
    );
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(0), "{out}");
    Ok(())
}

#[test]
fn yamllint_reports_a_duplicate_key_a_truthy_value_and_an_octal_value() -> TestResult {
    let dir = settled(&[("a.yml", CLEAN)])?;
    write(
        dir.path(),
        &[("a.yml", "---\na: 1\na: 2\nb: yes\nc: 010\n")],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("(key-duplicates)"), "{out}");
    assert!(out.contains("(truthy)"), "{out}");
    assert!(out.contains("(octal-values)"), "{out}");
    assert!(out.contains("yamllint: failed\n"), "{out}");
    Ok(())
}

#[test]
fn yamllint_requires_the_document_start() -> TestResult {
    let dir = settled(&[("a.yml", CLEAN)])?;
    write(dir.path(), &[("a.yml", "a: 1\n")])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("(document-start)"), "{out}");
    Ok(())
}

#[test]
fn fix_formats_a_file_and_yamllint_accepts_the_result() -> TestResult {
    let dir = settled(&[("a.yml", CLEAN)])?;
    write(dir.path(), &[("a.yml", "---\na:    1\nb: {c: true}\n")])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("== oxfmt (1 files)\n"), "{out}");
    fixed(dir.path())?;
    assert_eq!(fs::read_to_string(dir.path().join("a.yml"))?, CLEAN);
    Ok(())
}

#[test]
fn a_yamllint_config_of_the_project_fails_the_check() -> TestResult {
    let dir = settled(&[("a.yml", CLEAN)])?;
    write(dir.path(), &[("sub/.yamllint", "---\nextends: relaxed\n")])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(
        out.contains("sub/.yamllint is a config file of yamllint."),
        "{out}"
    );
    Ok(())
}
