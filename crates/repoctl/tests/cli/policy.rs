//! Real-tool regressions for rules that depend on framework or runtime context.

use super::common::{TestResult, check, settled, write};

const CLEAN: &str = "export const label = \"demo\";\n";
const EXTENSIONS: &[&str] = &["js", "mjs", "cjs", "jsx", "ts", "tsx", "mts", "cts"];

#[test]
fn test_setup_uses_hooks_without_applying_test_rules_to_scripts() -> TestResult {
    let dir = settled(&[("main.js", CLEAN)])?;
    let hooked = "let value;\nbeforeEach(() => { value = \"ready\"; });\nit(\"reads setup\", () => { expect(value).toBe(\"ready\"); });\n";
    let unwrapped = "const values = new Map();\nvalues.set(\"key\", \"ready\");\nit(\"reads setup\", () => { expect(values.get(\"key\")).toBe(\"ready\"); });\n";
    let script = "const values = new Map();\nvalues.set(\"key\", \"ready\");\n";
    for extension in EXTENSIONS {
        for kind in ["test", "spec"] {
            write(
                dir.path(),
                &[
                    (&format!("hooked.{kind}.{extension}"), hooked),
                    (&format!("unwrapped.{kind}.{extension}"), unwrapped),
                ],
            )?;
        }
        write(dir.path(), &[(&format!("script.{extension}"), script)])?;
    }
    let (_, out) = check(dir.path())?;
    assert!(!out.contains("vitest(no-hooks)"), "{out}");
    let diagnostics: Vec<_> = out
        .lines()
        .filter(|line| line.contains("vitest(require-hook)"))
        .collect();
    assert_eq!(diagnostics.len(), EXTENSIONS.len() * 2, "{out}");
    for extension in EXTENSIONS {
        for kind in ["test", "spec"] {
            assert!(
                diagnostics
                    .iter()
                    .any(|line| line.starts_with(&format!("unwrapped.{kind}.{extension}:2:"))),
                "{out}"
            );
        }
    }
    Ok(())
}

#[test]
fn node_imports_keep_protocol_enforcement_without_a_browser_only_ban() -> TestResult {
    let dir = settled(&[("main.js", CLEAN)])?;
    write(
        dir.path(),
        &[
            (
                "node-module.js",
                "import { readFileSync } from \"node:fs\";\nexport function readText() { return readFileSync(\"input\", \"utf8\"); }\n",
            ),
            (
                "bare-module.js",
                "import { readFileSync } from \"fs\";\nexport function readText() { return readFileSync(\"input\", \"utf8\"); }\n",
            ),
        ],
    )?;
    let (_, out) = check(dir.path())?;
    assert!(!out.contains("import(no-nodejs-modules)"), "{out}");
    assert!(out.contains("unicorn(prefer-node-protocol)"), "{out}");
    Ok(())
}

#[test]
fn typed_and_jsx_module_names_accept_pascal_and_kebab_case() -> TestResult {
    let dir = settled(&[("main.js", CLEAN)])?;
    for extension in ["ts", "mts", "cts", "jsx", "tsx"] {
        for name in ["Widget", "route-view", "bad_Name"] {
            write(
                dir.path(),
                &[(
                    &format!("{name}.{extension}"),
                    "export function Widget() { return \"ready\"; }\n",
                )],
            )?;
        }
    }
    write(dir.path(), &[("Widget.js", CLEAN)])?;
    let (_, out) = check(dir.path())?;
    let diagnostics: Vec<_> = out
        .lines()
        .filter(|line| line.contains("unicorn(filename-case)"))
        .collect();
    assert_eq!(diagnostics.len(), 6, "{out}");
    assert!(
        diagnostics
            .iter()
            .all(|line| line.starts_with("bad_Name.") || line.starts_with("Widget.js:")),
        "{out}"
    );
    Ok(())
}

#[test]
fn nested_yaml_titles_do_not_replace_document_titles() -> TestResult {
    let dir = settled(&[("README.md", "# Title\n")])?;
    write(
        dir.path(),
        &[(
            "README.md",
            "---\ntypography:\n  title:\n    size: 24\n---\n\n# Design\n",
        )],
    )?;
    let (_, out) = check(dir.path())?;
    assert!(out.contains("markdownlint-cli2: passed"), "{out}");
    write(
        dir.path(),
        &[(
            "README.md",
            "---\ntypography:\n  title:\n    size: 24\n---\n\nMissing heading.\n",
        )],
    )?;
    let (_, out) = check(dir.path())?;
    assert!(out.contains("MD041/first-line-heading"), "{out}");
    write(
        dir.path(),
        &[("README.md", "---\ntitle: Design\n---\n\n# Duplicate\n")],
    )?;
    let (_, out) = check(dir.path())?;
    assert!(out.contains("MD025/single-title"), "{out}");
    Ok(())
}

#[test]
fn pytest_fixtures_are_entrypoints_but_their_unused_locals_are_checked() -> TestResult {
    let dir = settled(&[("test_fixture.py", "\"\"\"Fixtures.\"\"\"\n")])?;
    write(
        dir.path(),
        &[(
            "test_fixture.py",
            "import pytest\n\n@pytest.fixture(autouse=True)\ndef managed_value():\n    unused_local = \"unused\"\n    return \"ready\"\n\ndef dead_helper():\n    return \"dead\"\n",
        )],
    )?;
    let (_, out) = check(dir.path())?;
    assert!(!out.contains("unused function 'managed_value'"), "{out}");
    assert!(out.contains("unused variable 'unused_local'"), "{out}");
    assert!(out.contains("unused function 'dead_helper'"), "{out}");
    Ok(())
}
