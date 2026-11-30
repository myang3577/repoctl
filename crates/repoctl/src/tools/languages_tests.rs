use std::path::PathBuf;

use super::detected;

fn paths(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(PathBuf::from).collect()
}

#[test]
fn a_language_is_detected_by_its_files() -> Result<(), Box<dyn std::error::Error>> {
    let names: Vec<&str> = detected(&paths(&["a.md", "b.txt"]))?
        .iter()
        .map(|language| language.name)
        .collect();
    assert_eq!(names, ["Markdown"]);
    assert!(detected(&paths(&["b.txt"]))?.is_empty());
    let css: Vec<&str> = detected(&paths(&["a/b.css"]))?
        .iter()
        .map(|language| language.name)
        .collect();
    assert_eq!(css, ["CSS"]);
    Ok(())
}

#[test]
fn each_data_language_is_detected_by_its_files() -> Result<(), Box<dyn std::error::Error>> {
    let names: Vec<&str> = detected(&paths(&[
        "a.json",
        "b.jsonc",
        "c.yml",
        ".github/workflows/ci.yml",
        "d.toml",
        "e.html",
    ]))?
    .iter()
    .map(|language| language.name)
    .collect();
    assert_eq!(names, ["JSON", "YAML", "GitHub Actions", "TOML", "HTML"]);
    Ok(())
}

#[test]
fn a_lock_file_is_not_a_file_of_a_data_language() -> Result<(), Box<dyn std::error::Error>> {
    assert!(detected(&paths(&["package-lock.json", "a/pnpm-lock.yaml"]))?.is_empty());
    Ok(())
}
