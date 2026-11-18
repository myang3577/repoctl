//! oxfmt and markdownlint-cli2, each through the real tool.

use std::fs;

use crate::common::{TestResult, check, repoctl, settled, text, write};

const CLEAN: &str = "# Title\n\nA short clean text.\n";

fn long_line() -> String {
    format!("# Title\n\n{}\n", "word ".repeat(30).trim_end())
}

#[test]
fn oxfmt_reports_an_unformatted_table_and_fix_formats_it() -> TestResult {
    let dir = settled(&[("a.md", CLEAN)])?;
    write(
        dir.path(),
        &[("a.md", "# Title\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n")],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("== oxfmt (1 files)\n"), "{out}");
    assert!(out.contains("oxfmt: failed\n"), "{out}");
    let fixed = repoctl(dir.path(), &["fix"])?;
    assert_eq!(fixed.status.code(), Some(0), "{}", text(&fixed.stdout));
    assert!(fs::read_to_string(dir.path().join("a.md"))?.contains("| a   | b   |"));
    Ok(())
}

#[test]
fn a_nested_oxfmt_config_fails_the_check_and_does_not_change_the_result() -> TestResult {
    let dir = settled(&[("a.md", CLEAN)])?;
    let nested = "{ \"printWidth\": 20, \"proseWrap\": \"always\" }\n";
    write(
        dir.path(),
        &[
            ("sub/.oxfmtrc.json", nested),
            (
                "sub/b.md",
                "# Title\n\nA line that is longer than twenty characters.\n",
            ),
        ],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(
        out.contains("sub/.oxfmtrc.json is a config file of oxfmt."),
        "{out}"
    );
    assert!(
        out.contains("All matched files use the correct format."),
        "{out}"
    );
    Ok(())
}

#[test]
fn markdownlint_reports_a_long_line_under_its_header() -> TestResult {
    let dir = settled(&[("a.md", CLEAN)])?;
    write(dir.path(), &[("a.md", &long_line())])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("== markdownlint-cli2 (1 files)\n"), "{out}");
    assert!(out.contains("a.md:3:101 error MD013/line-length"), "{out}");
    Ok(())
}

#[test]
fn a_file_name_with_glob_characters_is_a_literal_path() -> TestResult {
    let dir = settled(&[("a.md", CLEAN)])?;
    write(dir.path(), &[("a[1].md", &long_line())])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(
        out.contains("a[1].md:3:101 error MD013/line-length"),
        "{out}"
    );
    Ok(())
}

#[test]
fn a_nested_markdownlint_config_fails_the_check_and_does_not_change_the_result() -> TestResult {
    let dir = settled(&[("a.md", CLEAN)])?;
    write(
        dir.path(),
        &[
            (
                "sub/.markdownlint-cli2.jsonc",
                "{ \"config\": { \"default\": false } }\n",
            ),
            ("sub/b.md", &long_line()),
        ],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(
        out.contains("sub/.markdownlint-cli2.jsonc is a config file of markdownlint-cli2."),
        "{out}"
    );
    assert!(
        out.contains("sub/b.md:3:101 error MD013/line-length"),
        "{out}"
    );
    Ok(())
}

#[test]
fn a_config_above_the_repository_does_not_change_the_result() -> TestResult {
    let parent = tempfile::tempdir()?;
    fs::write(
        parent.path().join(".markdownlint-cli2.jsonc"),
        "{ \"config\": { \"default\": false } }\n",
    )?;
    let root = parent.path().join("repo");
    fs::create_dir(&root)?;
    crate::common::git(&root, &["init", "-q"])?;
    write(&root, &[("a.md", CLEAN)])?;
    assert_eq!(repoctl(&root, &["fix"])?.status.code(), Some(0));
    write(&root, &[("a.md", &long_line())])?;
    let (code, out) = check(&root)?;
    assert_eq!(code, Some(1));
    assert!(out.contains("a.md:3:101 error MD013/line-length"), "{out}");
    Ok(())
}
