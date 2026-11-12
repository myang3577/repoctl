use std::fs;

use structlint::Rule;

use super::TestResult;
use super::directories::{directory_rules, numbered, touch};

/// A tree with a file `src/a.py` that is too long and that `.gitattributes` marks as
/// generated. With `repository`, the tree has a `.git` directory.
fn long_file_marked_as_generated(repository: bool) -> Result<tempfile::TempDir, std::io::Error> {
    let root = tempfile::tempdir()?;
    if repository {
        fs::create_dir_all(root.path().join(".git"))?;
    }
    fs::create_dir_all(root.path().join("src"))?;
    fs::write(root.path().join("src/a.py"), "x = 1\n".repeat(501))?;
    fs::write(
        root.path().join(".gitattributes"),
        "src/a.py linguist-generated\n",
    )?;
    Ok(root)
}

#[test]
fn generated_and_vendored_files_are_skipped() -> TestResult {
    let root = tempfile::tempdir()?;
    touch(root.path(), &numbered("m", 15, ".py"))?;
    touch(root.path(), &numbered("vendor/m", 20, ".py"))?;
    fs::write(root.path().join("schema.py"), "x = 1\n".repeat(501))?;
    fs::write(
        root.path().join(".gitattributes"),
        "# Generated code\n\n* text=auto\nschema.py linguist-generated\nvendor/** linguist-vendored=true\n",
    )?;
    assert_eq!(directory_rules(root.path())?, []);
    Ok(())
}

#[test]
fn unset_attributes_do_not_skip() -> TestResult {
    let root = tempfile::tempdir()?;
    fs::write(root.path().join("a.py"), "x = 1\n".repeat(501))?;
    for unset in [
        "-linguist-generated",
        "!linguist-generated",
        "linguist-generated=false",
    ] {
        fs::write(
            root.path().join(".gitattributes"),
            format!("a.py {unset}\n"),
        )?;
        assert_eq!(
            directory_rules(root.path())?,
            [(Rule::FileLength, "a.py".to_owned())]
        );
    }
    Ok(())
}

#[test]
fn deepest_attributes_file_decides() -> TestResult {
    let root = tempfile::tempdir()?;
    touch(root.path(), &["sub/a.py".to_owned()])?;
    fs::write(root.path().join("sub/a.py"), "x = 1\n".repeat(501))?;
    fs::write(root.path().join("sub/b.py"), "x = 1\n".repeat(501))?;
    fs::write(
        root.path().join(".gitattributes"),
        "*.py linguist-generated\n",
    )?;
    fs::write(
        root.path().join("sub/.gitattributes"),
        "a.py -linguist-generated\n",
    )?;
    assert_eq!(
        directory_rules(root.path())?,
        [(Rule::FileLength, "sub/a.py".to_owned())]
    );
    Ok(())
}

#[test]
fn attributes_of_the_repository_root_apply_to_a_subdirectory() -> TestResult {
    let root = long_file_marked_as_generated(true)?;
    assert_eq!(directory_rules(&root.path().join("src"))?, []);
    assert_eq!(directory_rules(&root.path().join("src/a.py"))?, []);
    Ok(())
}

#[test]
fn attributes_above_a_tree_outside_a_repository_do_not_apply() -> TestResult {
    let root = long_file_marked_as_generated(false)?;
    assert_eq!(
        directory_rules(&root.path().join("src"))?,
        [(Rule::FileLength, "a.py".to_owned())]
    );
    Ok(())
}

#[test]
fn patterns_that_are_not_valid_are_an_error() -> TestResult {
    let root = tempfile::tempdir()?;
    fs::write(root.path().join("a.py"), "x = 1\n")?;
    fs::write(
        root.path().join(".gitattributes"),
        "a[z-a].py linguist-generated\n",
    )?;
    assert!(structlint::check_paths(&[root.path().to_path_buf()]).is_err());
    Ok(())
}
