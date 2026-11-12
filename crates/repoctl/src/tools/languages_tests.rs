use std::path::PathBuf;

use super::{LANGUAGES, check_covered, detected};

fn paths(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(PathBuf::from).collect()
}

fn problem(names: &[&str]) -> String {
    check_covered(LANGUAGES, &paths(names))
        .err()
        .map(|fatal| fatal.to_string())
        .unwrap_or_default()
}

#[test]
fn a_file_of_a_language_is_covered() {
    assert_eq!(problem(&["src/lib.rs", "a/b/README.md"]), "");
}

#[test]
fn a_file_type_that_is_not_source_code_is_covered() {
    let names = [
        "Cargo.lock",
        "notes.txt",
        "a/Cargo.toml",
        "ci.yml",
        "ci.yaml",
        "package.json",
        "tsconfig.jsonc",
        "logo.png",
        "photo.jpg",
        "photo.jpeg",
        "anim.gif",
        "icon.svg",
        "favicon.ico",
        "pic.webp",
        "paper.pdf",
        "data.csv",
        ".gitignore",
        "sub/.gitattributes",
        ".editorconfig",
        ".npmrc",
        ".python-version",
        ".node-version",
        "LICENSE",
        "LICENSE-MIT",
        "crates/a/LICENSE-APACHE",
        "go.mod",
        "a/go.sum",
        "go.work",
        "go.work.sum",
    ];
    assert_eq!(problem(&names), "");
}

#[test]
fn a_file_that_no_language_covers_is_an_error_with_the_list_and_the_fix() {
    let text = problem(&["a.sh", "src/lib.rs", "run.sh", "Makefile"]);
    assert!(
        text.starts_with("no language of repoctl covers these files"),
        "{text}"
    );
    assert!(
        text.contains("\nrepoctl:   a.sh\nrepoctl:   run.sh\nrepoctl:   Makefile\n"),
        "{text}"
    );
    assert!(!text.contains("lib.rs"), "{text}");
    assert!(
        text.contains("mark the files as generated or vendored in `.gitattributes`"),
        "{text}"
    );
}

#[test]
fn a_language_is_detected_by_its_files() -> Result<(), Box<dyn std::error::Error>> {
    let names: Vec<&str> = detected(&paths(&["a.md", "b.txt"]))?
        .iter()
        .map(|language| language.name)
        .collect();
    assert_eq!(names, ["Markdown"]);
    assert!(detected(&paths(&["b.txt"]))?.is_empty());
    Ok(())
}
