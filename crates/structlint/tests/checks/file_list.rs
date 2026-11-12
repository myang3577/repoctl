use std::fs;
use std::path::PathBuf;

use structlint::Rule;

use super::TestResult;
use super::directories::numbered;

fn paths(names: &[String]) -> Vec<PathBuf> {
    names.iter().map(PathBuf::from).collect()
}

#[test]
fn checks_only_the_listed_files() -> TestResult {
    let root = tempfile::tempdir()?;
    let long = "# a\n# b\n# c\n# d\nx = 1\n";
    fs::write(root.path().join("bad.py"), long)?;
    fs::write(root.path().join("other.py"), long)?;
    let files = [PathBuf::from("bad.py")];
    let diagnostics = structlint::check_files(root.path(), &files, &files)?;
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].path, PathBuf::from("bad.py"));
    assert_eq!(diagnostics[0].rule, Rule::CommentBlock);
    Ok(())
}

#[test]
fn skips_unsupported_extensions() -> TestResult {
    let root = tempfile::tempdir()?;
    fs::write(root.path().join("notes.txt"), "# a\n# b\n# c\n# d\n")?;
    let files = [PathBuf::from("notes.txt")];
    assert_eq!(structlint::check_files(root.path(), &files, &files)?, []);
    Ok(())
}

#[test]
fn directory_size_counts_all_files() -> TestResult {
    let root = tempfile::tempdir()?;
    let names = numbered("pkg/m", 16, ".py");
    fs::create_dir(root.path().join("pkg"))?;
    for name in &names {
        fs::write(root.path().join(name), "x = 1\n")?;
    }
    let all = paths(&names);
    let diagnostics = structlint::check_files(root.path(), &all[..1], &all)?;
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].path, PathBuf::from("pkg"));
    assert_eq!(diagnostics[0].rule, Rule::DirectorySize);
    Ok(())
}

#[test]
fn directory_size_ignores_directories_without_listed_files() -> TestResult {
    let root = tempfile::tempdir()?;
    let names = numbered("pkg/m", 16, ".py");
    fs::create_dir(root.path().join("pkg"))?;
    for name in &names {
        fs::write(root.path().join(name), "x = 1\n")?;
    }
    fs::write(root.path().join("a.py"), "x = 1\n")?;
    let mut all = paths(&names);
    all.push(PathBuf::from("a.py"));
    let files = [PathBuf::from("a.py")];
    assert_eq!(structlint::check_files(root.path(), &files, &all)?, []);
    Ok(())
}

#[test]
fn directory_size_reports_the_root_as_a_dot() -> TestResult {
    let root = tempfile::tempdir()?;
    let names = numbered("m", 16, ".py");
    for name in &names {
        fs::write(root.path().join(name), "x = 1\n")?;
    }
    let all = paths(&names);
    let diagnostics = structlint::check_files(root.path(), &all, &all)?;
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].path, PathBuf::from("."));
    Ok(())
}

#[test]
fn a_new_subdirectory_counts_for_its_parent() -> TestResult {
    let root = tempfile::tempdir()?;
    let mut names = numbered("m", 15, ".py");
    names.push("sub/n.py".to_owned());
    fs::create_dir(root.path().join("sub"))?;
    for name in &names {
        fs::write(root.path().join(name), "x = 1\n")?;
    }
    let all = paths(&names);
    let files = [PathBuf::from("sub/n.py")];
    let diagnostics = structlint::check_files(root.path(), &files, &all)?;
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].path, PathBuf::from("."));
    Ok(())
}

#[test]
fn a_missing_file_is_an_error() -> TestResult {
    let root = tempfile::tempdir()?;
    let files = [PathBuf::from("missing.py")];
    assert!(structlint::check_files(root.path(), &files, &files).is_err());
    Ok(())
}
