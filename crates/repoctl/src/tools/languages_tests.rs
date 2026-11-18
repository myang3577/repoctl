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
