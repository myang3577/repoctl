use std::fs;
use std::path::Path;

use crate::run::pin::is_pinned;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The output of `mise ls --current --json rust` (mise 2026.11.3) for a config at `path`.
fn output(path: &Path) -> String {
    format!(
        r#"[
  {{
    "version": "1.99.1",
    "requested_version": "1.99.1",
    "install_path": "/home/user/.local/share/mise/installs/rust/1.99.1",
    "source": {{
      "type": "mise.toml",
      "path": {}
    }},
    "symlinked_to": "/home/user/.local/share/mise/installs/rust/1.99.1",
    "installed": true,
    "active": true
  }}
]"#,
        serde_json::Value::String(path.display().to_string())
    )
}

fn pinned_in(root: &Path, name: &str) -> Result<bool, Box<dyn std::error::Error>> {
    let config = root.join(name);
    fs::write(&config, "")?;
    Ok(is_pinned(&output(&config), root)?)
}

#[test]
fn a_mise_toml_inside_the_repository_is_a_pin() -> TestResult {
    let dir = tempfile::tempdir()?;
    assert!(pinned_in(dir.path(), "mise.toml")?);
    Ok(())
}

#[test]
fn a_mise_toml_in_a_subdirectory_of_the_repository_is_a_pin() -> TestResult {
    let dir = tempfile::tempdir()?;
    fs::create_dir(dir.path().join(".config"))?;
    assert!(pinned_in(dir.path(), ".config/mise.toml")?);
    Ok(())
}

#[test]
fn other_names_are_not_a_pin() -> TestResult {
    let dir = tempfile::tempdir()?;
    for name in [".mise.toml", "mise.local.toml", ".tool-versions"] {
        assert!(!pinned_in(dir.path(), name)?, "{name}");
    }
    Ok(())
}

#[test]
fn a_config_outside_the_repository_is_not_a_pin() -> TestResult {
    let repository = tempfile::tempdir()?;
    let other = tempfile::tempdir()?;
    let config = other.path().join("mise.toml");
    fs::write(&config, "")?;
    assert!(!is_pinned(&output(&config), repository.path())?);
    Ok(())
}

#[test]
fn nothing_pinned_is_an_empty_list() -> TestResult {
    let dir = tempfile::tempdir()?;
    assert!(!is_pinned("[]", dir.path())?);
    Ok(())
}

#[test]
fn a_path_that_differs_only_by_a_link_is_the_same_path() -> TestResult {
    let dir = tempfile::tempdir()?;
    let real = dir.path().join("real");
    fs::create_dir(&real)?;
    fs::write(real.join("mise.toml"), "")?;
    let linked = dir.path().join("linked");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&real, &linked)?;
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(&real, &linked)?;
    assert!(is_pinned(&output(&linked.join("mise.toml")), &real)?);
    Ok(())
}

#[test]
fn output_that_is_not_a_list_is_an_error() -> TestResult {
    let dir = tempfile::tempdir()?;
    assert!(is_pinned("{}", dir.path()).is_err());
    assert!(is_pinned("not json", dir.path()).is_err());
    Ok(())
}
