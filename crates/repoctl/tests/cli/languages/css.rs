//! Biome on CSS, through the real tool.

use std::fs;

use crate::common::{TestResult, check, fixed, repoctl, repository, settled, text, write};

const CLEAN: &str = "a {\n  color: red;\n}\n";
const TAILWIND: &str = "@theme {\n  --color-brand: red;\n}\n\n.button {\n  @apply p-4;\n}\n";

#[test]
fn biome_is_selected_for_css_files_only() -> TestResult {
    let css = repository(&[("a.css", CLEAN)])?;
    let selected = text(&repoctl(css.path(), &["tools"])?.stdout);
    assert!(
        selected.starts_with("biome: 2.5.15, 1 files (**/*.css)\n"),
        "{selected}"
    );
    let other = repository(&[("a.md", "# A\n")])?;
    let selected = text(&repoctl(other.path(), &["tools"])?.stdout);
    assert!(!selected.contains("biome"), "{selected}");
    Ok(())
}

#[test]
fn a_clean_file_passes_and_tailwind_directives_parse() -> TestResult {
    let dir = settled(&[("a.css", CLEAN), ("b.css", TAILWIND)])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("biome: passed\n"), "{out}");
    Ok(())
}

#[test]
fn fix_writes_the_config_and_check_reports_a_manual_edit() -> TestResult {
    let dir = settled(&[("a.css", CLEAN)])?;
    let generated = fs::read_to_string(dir.path().join("biome.json"))?;
    assert!(
        generated.contains("\"tailwindDirectives\": true"),
        "{generated}"
    );
    write(dir.path(), &[("biome.json", "{}\n")])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(
        out.contains("differs from the generated file of biome"),
        "{out}"
    );
    fixed(dir.path())?;
    assert_eq!(
        fs::read_to_string(dir.path().join("biome.json"))?,
        generated
    );
    Ok(())
}

#[test]
fn a_lint_error_fails_the_check() -> TestResult {
    let dir = settled(&[("a.css", CLEAN)])?;
    write(
        dir.path(),
        &[("a.css", "a {\n  color: red;\n  color: blue;\n}\n")],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("== biome (1 files)\n"), "{out}");
    assert!(out.contains("noDuplicateProperties"), "{out}");
    assert!(out.contains("biome: failed\n"), "{out}");
    Ok(())
}

#[test]
fn fix_formats_a_file() -> TestResult {
    let dir = settled(&[("a.css", CLEAN)])?;
    write(dir.path(), &[("a.css", "a{color:red;}\n")])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    fixed(dir.path())?;
    assert_eq!(fs::read_to_string(dir.path().join("a.css"))?, CLEAN);
    Ok(())
}

#[test]
fn fix_does_not_apply_an_unsafe_fix() -> TestResult {
    let dir = settled(&[("a.css", CLEAN)])?;
    let source = "a {\n  color: red;\n  color: blue;\n}\n";
    write(dir.path(), &[("a.css", source)])?;
    let output = repoctl(dir.path(), &["fix"])?;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(fs::read_to_string(dir.path().join("a.css"))?, source);
    Ok(())
}

#[test]
fn a_skip_removes_a_file_from_biome() -> TestResult {
    let dir = settled(&[("a.css", CLEAN), ("b.css", CLEAN)])?;
    write(
        dir.path(),
        &[
            ("b.css", "b{color:red;}\n"),
            (
                "repoctl.toml",
                "[[skip]]\ntool = \"biome\"\npath = \"b.css\"\nreason = \"generated\"\n",
            ),
        ],
    )?;
    let (code, out) = check(dir.path())?;
    assert!(out.contains("== biome (1 files)\n"), "{out}");
    assert_eq!(code, Some(0), "{out}");
    Ok(())
}

#[test]
fn a_nested_biome_config_fails_the_check() -> TestResult {
    let dir = settled(&[("a.css", CLEAN)])?;
    write(dir.path(), &[("sub/biome.json", "{}\n")])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(
        out.contains("sub/biome.json is a config file of biome."),
        "{out}"
    );
    Ok(())
}

#[test]
fn biome_does_not_touch_other_languages() -> TestResult {
    let dir = settled(&[("a.css", CLEAN), ("a.json", "{\"a\":1}\n")])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("== biome (1 files)\n"), "{out}");
    Ok(())
}
