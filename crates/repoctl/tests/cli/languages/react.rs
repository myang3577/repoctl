//! The React, accessibility, and render rules of oxlint, each through the real tool.

use super::typescript::{CLEAN, assert_passes};
use crate::common::{TestResult, check, fixed, repository, settled, write};

#[test]
fn a_tsx_file_with_two_components_fails() -> TestResult {
    let dir = repository(&[("a.ts", CLEAN)])?;
    fixed(dir.path())?;
    write(
        dir.path(),
        &[(
            "src/two.tsx",
            "export function Alpha(): unknown {\n  return <div />;\n}\n\nexport function Beta(): unknown {\n  \
             return <div />;\n}\n",
        )],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    assert!(
        out.contains("Declare only one React component per file"),
        "{out}"
    );
    Ok(())
}

#[test]
fn the_jsx_a11y_and_react_perf_plugins_run() -> TestResult {
    let dir = repository(&[("a.ts", CLEAN)])?;
    fixed(dir.path())?;
    write(
        dir.path(),
        &[(
            "src/page.tsx",
            "export function Page(): unknown {\n  return <img src=\"x\" style={{ width: 1 }} />;\n}\n",
        )],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("Missing `alt` attribute."), "{out}");
    assert!(
        out.contains("JSX attribute values should not contain objects created in the same scope."),
        "{out}"
    );
    Ok(())
}

fn greeting_project() -> Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    settled(&[(
        "src/greeting.tsx",
        "import type { ReactElement } from \"react\";\n\nexport function Greeting(): ReactElement {\n  \
         return <p>Hello</p>;\n}\n",
    )])
}

#[test]
fn a_clean_tsx_component_without_a_react_import_passes() -> TestResult {
    let dir = greeting_project()?;
    assert_passes(&dir)
}

#[test]
fn spreading_props_is_fine_on_a_dom_element_and_fails_on_a_component() -> TestResult {
    let dir = greeting_project()?;
    let page = "import type { ComponentProps, ReactElement } from \"react\";\n\nimport { Greeting } \
                from \"./greeting\";\n\nexport function Page(props: ComponentProps<\"input\">): \
                ReactElement {\n  return (\n    <div>\n      <input {...props} />\n      <Greeting \
                {...props} />\n    </div>\n  );\n}\n";
    write(dir.path(), &[("src/page.tsx", page)])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    assert!(
        out.contains("src/page.tsx:9:17: Prop spreading is forbidden"),
        "{out}"
    );
    assert!(!out.contains("src/page.tsx:8:"), "{out}");
    Ok(())
}
