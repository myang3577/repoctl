//! oxfmt and html-validate on HTML.

use std::fs;

use crate::common::{TestResult, check, fixed, repoctl, settled, text, write};

const CLEAN: &str = "<!doctype html>
<html lang=\"en\">
  <head>
    <title>A</title>
  </head>
  <body>
    <p>Text<br /></p>
  </body>
</html>
";

#[test]
fn a_clean_file_passes_and_the_config_is_generated() -> TestResult {
    let dir = settled(&[("a.html", CLEAN)])?;
    let selected = text(&repoctl(dir.path(), &["tools"])?.stdout);
    assert!(
        selected.contains("html-validate: 11.23.0, 1 files"),
        "{selected}"
    );
    assert!(dir.path().join(".htmlvalidate.json").exists());
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(0), "{out}");
    Ok(())
}

#[test]
fn html_validate_reports_a_duplicate_id_and_a_missing_alt() -> TestResult {
    let dir = settled(&[("a.html", CLEAN)])?;
    let page = CLEAN.replace(
        "<p>Text<br /></p>",
        "<p id=\"a\">Text</p>\n    <p id=\"a\">Text</p>\n    <img src=\"a.png\" />",
    );
    write(dir.path(), &[("a.html", &page)])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("no-dup-id"), "{out}");
    assert!(out.contains("wcag/h37"), "{out}");
    assert!(out.contains("html-validate: failed\n"), "{out}");
    Ok(())
}

#[test]
fn fix_formats_a_file() -> TestResult {
    let dir = settled(&[("a.html", CLEAN)])?;
    let messy = CLEAN.replace("    <p>Text<br /></p>\n", "<p>Text<br></p>\n");
    write(dir.path(), &[("a.html", &messy)])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    fixed(dir.path())?;
    assert_eq!(fs::read_to_string(dir.path().join("a.html"))?, CLEAN);
    Ok(())
}
