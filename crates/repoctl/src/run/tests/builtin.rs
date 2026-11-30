use std::fs;
use std::path::PathBuf;

use super::{TestResult, execute};
use crate::run::{Job, Work};
use crate::tools::BuiltIn;

fn run_structlint(root: &std::path::Path, names: &[&str]) -> (bool, String) {
    let files: Vec<PathBuf> = names.iter().map(PathBuf::from).collect();
    let job = Job {
        selection: 0,
        priority: 1,
        detail: String::new(),
        work: Work::BuiltIn {
            tool: BuiltIn::Structlint,
            root,
            files: &files,
            all_files: &files,
        },
    };
    let results = execute(vec![job], 1).unwrap_or_default();
    let outcome = &results[0].outcome;
    assert_eq!(outcome.stderr.len(), 0);
    (
        outcome.passed,
        String::from_utf8_lossy(&outcome.stdout).into_owned(),
    )
}

#[test]
fn a_clean_file_passes_with_no_output() -> TestResult {
    let dir = tempfile::tempdir()?;
    fs::write(dir.path().join("a.py"), "x = 1\n")?;
    assert_eq!(run_structlint(dir.path(), &["a.py"]), (true, String::new()));
    Ok(())
}

#[test]
fn problems_print_like_the_structlint_binary() -> TestResult {
    let dir = tempfile::tempdir()?;
    fs::write(dir.path().join("a.py"), "# a\n# b\n# c\n# d\nx = 1\n")?;
    let (passed, text) = run_structlint(dir.path(), &["a.py"]);
    assert!(!passed);
    assert!(text.starts_with(
        "a.py:1: comment-block: comment block has 4 lines (limit 3)\nhelp: comment-block: "
    ));
    assert!(text.ends_with("structlint: 1 problems\n"));
    Ok(())
}

#[test]
fn an_error_of_structlint_is_a_failure_with_the_text() -> TestResult {
    let dir = tempfile::tempdir()?;
    fs::write(dir.path().join("a.py"), [0xff, 0xfe])?;
    let (passed, text) = run_structlint(dir.path(), &["a.py"]);
    assert!(!passed);
    assert!(text.starts_with("structlint: cannot read "));
    assert!(text.contains("a.py"));
    Ok(())
}
