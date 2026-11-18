//! oxfmt, oxlint, tsc, and knip on TypeScript and JavaScript, each through the real tool.
//! The tests with `node_modules` need the network for the package install.

use std::path::Path;
use std::process::Command;

use super::common::{
    TestResult, check, check_cannot_run, fixed, repoctl, repository, settled, write,
};

const CLEAN: &str = "export function add(left: number, right: number): number {\n  return left + \
                     right;\n}\n";
const MISE: &str = "[tools]\nnode = \"26.13.1\"\n";
const PACKAGE: &str = "{\n  \"name\": \"demo\",\n  \"version\": \"1.0.0\",\n  \"private\": true,\n  \
                       \"type\": \"module\",\n  \"devDependencies\": { \"typescript\": \"7.0.2\", \
                       \"knip\": \"6.45.1\" }\n}\n";
const GITIGNORE: &str = "node_modules\n";
const TSCONFIG: &str = r#"{
  "compilerOptions": {
    "target": "esnext", "module": "preserve", "moduleResolution": "bundler", "types": [],
    "strict": true, "exactOptionalPropertyTypes": true, "noFallthroughCasesInSwitch": true,
    "noImplicitOverride": true, "noImplicitReturns": true,
    "noPropertyAccessFromIndexSignature": true, "noUncheckedIndexedAccess": true,
    "noUnusedLocals": true, "noUnusedParameters": true, "allowUnreachableCode": false,
    "allowUnusedLabels": false, "verbatimModuleSyntax": true, "noEmit": true
  },
  "include": ["src"]
}
"#;

fn project_files<'a>(extra: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    let mut files = vec![
        (".gitignore", GITIGNORE),
        ("mise.toml", MISE),
        ("package.json", PACKAGE),
        ("tsconfig.json", TSCONFIG),
        ("src/index.ts", CLEAN),
    ];
    files.extend_from_slice(extra);
    files
}

/// Runs the package install of the project with the pinned node.
fn install(directory: &Path) -> TestResult {
    let status = Command::new("mise")
        .args(["x", "--", "npm", "install", "--no-audit", "--no-fund"])
        .current_dir(directory)
        .env("MISE_TRUSTED_CONFIG_PATHS", std::env::temp_dir())
        .status()?;
    assert!(status.success(), "npm install");
    Ok(())
}

/// A project with the packages installed and the generated files written.
fn settled_project(
    extra: &[(&str, &str)],
) -> Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    let dir = repository(&project_files(extra))?;
    install(dir.path())?;
    fixed(dir.path())?;
    Ok(dir)
}

#[test]
fn oxfmt_and_oxlint_check_a_file_without_a_project() -> TestResult {
    let dir = repository(&[("a.ts", CLEAN)])?;
    fixed(dir.path())?;
    write(
        dir.path(),
        &[("a.ts", "export const value = [1,2]\nconsole.log(value)\n")],
    )?;
    let (code, out) = check(dir.path())?;
    assert!(out.contains("== oxfmt (1 files)\n"), "{out}");
    assert!(out.contains("== oxlint (1 files)\n"), "{out}");
    assert!(
        out.contains("a.ts:2:1: Unexpected console statement."),
        "{out}"
    );
    assert!(out.contains("oxfmt: failed\n"), "{out}");
    assert_eq!(code, Some(1));
    assert!(!out.contains("tsc"), "{out}");
    Ok(())
}

#[test]
fn a_javascript_file_without_a_tsconfig_is_linted_and_does_not_fail_the_type_aware_run()
-> TestResult {
    let dir = repository(&[("a.js", "export const label = \"demo\";\n")])?;
    fixed(dir.path())?;
    write(
        dir.path(),
        &[("a.js", "var label = \"demo\";\nexport { label };\n")],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("a.js:1:1: Unexpected var"), "{out}");
    assert!(out.contains("oxlint: failed\n"), "{out}");
    Ok(())
}

#[test]
fn a_missing_node_modules_stops_the_run_with_the_hint() -> TestResult {
    let dir = repository(&project_files(&[]))?;
    let text = check_cannot_run(dir.path())?;
    assert!(text.contains("node_modules is missing in "), "{text}");
    assert!(text.contains("(needed by tsc, knip)"), "{text}");
    assert!(
        text.contains("Run the package install of the project"),
        "{text}"
    );
    Ok(())
}

#[test]
fn a_project_that_is_clean_passes_every_tool() -> TestResult {
    let dir = settled_project(&[])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(0), "{out}");
    for tool in ["oxfmt", "oxlint", "tsc", "knip"] {
        assert!(out.contains(&format!("{tool}: passed\n")), "{out}");
    }
    Ok(())
}

#[test]
fn a_type_aware_rule_and_tsc_report_findings_under_their_headers() -> TestResult {
    let dir = settled_project(&[])?;
    write(
        dir.path(),
        &[(
            "src/index.ts",
            "export async function load(): Promise<number> {\n  return 1;\n}\n\nexport function \
             run(): void {\n  load();\n}\n\nexport const text: string = 1;\n",
        )],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("typescript(no-floating-promises)"), "{out}");
    assert!(out.contains("== tsc (.)\n"), "{out}");
    assert!(
        out.contains("Type 'number' is not assignable to type 'string'"),
        "{out}"
    );
    Ok(())
}

#[test]
fn an_unused_disable_directive_fails_and_a_used_type_aware_one_passes() -> TestResult {
    let dir = settled_project(&[])?;
    let used = "export function pick(text: string): string {\n  // oxlint-disable-next-line \
                typescript/no-unnecessary-type-assertion\n  return text as string;\n}\n";
    write(dir.path(), &[("src/index.ts", used)])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(0), "{out}");
    write(
        dir.path(),
        &[(
            "src/index.ts",
            &format!("// oxlint-disable-next-line eslint/no-console\n{CLEAN}"),
        )],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("Unused oxlint-disable directive"), "{out}");
    Ok(())
}

#[test]
fn a_nested_oxlint_config_fails_the_check_and_does_not_change_the_result() -> TestResult {
    let dir = settled_project(&[])?;
    write(
        dir.path(),
        &[
            (
                "src/.oxlintrc.json",
                "{ \"rules\": { \"eslint/no-console\": \"off\" } }\n",
            ),
            (
                "src/index.ts",
                "export const value = 1;\nconsole.log(value);\n",
            ),
        ],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(
        out.contains("src/.oxlintrc.json is a config file of oxlint."),
        "{out}"
    );
    assert!(out.contains("Unexpected console statement."), "{out}");
    Ok(())
}

#[test]
fn a_tsconfig_that_weakens_an_option_fails_the_check_under_repoctl() -> TestResult {
    let dir = settled_project(&[])?;
    let weaker = TSCONFIG.replace("\"strict\": true", "\"strict\": false");
    write(dir.path(), &[("tsconfig.json", &weaker)])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("== repoctl\n"), "{out}");
    assert!(
        out.contains(
            "tsconfig.json: `compilerOptions.strict` is false, and repoctl requires true."
        ),
        "{out}"
    );
    Ok(())
}

#[test]
fn an_option_that_a_child_config_turns_off_fails_the_check() -> TestResult {
    let dir = settled_project(&[])?;
    write(
        dir.path(),
        &[
            ("tsconfig.base.json", TSCONFIG),
            (
                "tsconfig.json",
                "{ \"extends\": \"./tsconfig.base.json\", \"compilerOptions\": { \"noUnusedLocals\": \
                 false }, \"include\": [\"src\"] }\n",
            ),
        ],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(
        out.contains("`compilerOptions.noUnusedLocals` is false"),
        "{out}"
    );
    Ok(())
}

#[test]
fn knip_reports_an_unused_file_under_its_header() -> TestResult {
    let dir = settled_project(&[])?;
    write(
        dir.path(),
        &[("src/unused.ts", "export const unused = 1;\n")],
    )?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1));
    assert!(out.contains("== knip (.)\n"), "{out}");
    assert!(out.contains("Unused files"), "{out}");
    assert!(out.contains("src/unused.ts"), "{out}");
    Ok(())
}

#[test]
fn a_package_in_a_subdirectory_with_pnpm_runs_tsc_and_knip_there() -> TestResult {
    let mise = "[tools]\nnode = \"26.13.1\"\npnpm = \"12.18.0\"\n";
    let dir = repository(&[
        (".gitignore", GITIGNORE),
        ("mise.toml", mise),
        ("app/package.json", PACKAGE),
        ("app/tsconfig.json", TSCONFIG),
        ("app/src/index.ts", CLEAN),
    ])?;
    let status = Command::new("mise")
        .args(["x", "--", "pnpm", "install"])
        .current_dir(dir.path().join("app"))
        .env("MISE_TRUSTED_CONFIG_PATHS", std::env::temp_dir())
        .status()?;
    assert!(status.success(), "pnpm install");
    fixed(dir.path())?;
    write(
        dir.path(),
        &[("app/src/index.ts", "export const text: string = 1;\n")],
    )?;
    let output = repoctl(dir.path(), &["check"])?;
    let out = super::common::text(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{out}");
    assert!(out.contains("== tsc (app)\n"), "{out}");
    assert!(out.contains("knip: passed\n"), "{out}");
    Ok(())
}

const THING: &str = "export function thing(): string {\n  return \"x\";\n}\n";
const USES_THING: &str = "import { thing } from \"../features/x/thing\";\n\nexport function use(): \
                          string {\n  return thing();\n}\n";
const USES_SHARED: &str = "import { shared } from \"../shared/util\";\n\nexport function use(): \
                           string {\n  return shared();\n}\n";
const GLOBAL_RESTRICTION: &str = "[[rules]]\ntool = \"oxlint\"\nkey = \
                                  \"rules.eslint/no-restricted-imports\"\nreason = \"No legacy \
                                  code\"\nvalue = [\"error\", { patterns = [{ group = \
                                  [\"**/legacy/**\"] }] }]\n\n";
const BOUNDARY_ENTRY: &str = "[[rules]]\ntool = \"oxlint\"\nkey = \"rules.eslint/no-restricted-imports\"\n\
                        files = [\"src/components/**\"]\nreason = \"Components must not import \
                        features\"\nvalue = [\"error\", { patterns = [{ group = [\"**/features/**\"], \
                        message = \"A component must not import a feature.\" }] }]\n";

fn boundary() -> String {
    format!("{GLOBAL_RESTRICTION}{BOUNDARY_ENTRY}")
}

fn assert_passes(dir: &tempfile::TempDir) -> TestResult {
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("oxlint: passed\n"), "{out}");
    Ok(())
}

fn boundary_project() -> Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    settled(&[
        ("repoctl.toml", &boundary()),
        ("src/legacy/old.ts", "export const old = \"z\";\n"),
        ("src/features/x/thing.ts", THING),
        (
            "src/shared/util.ts",
            "export function shared(): string {\n  return \"y\";\n}\n",
        ),
        ("src/components/card.ts", CLEAN),
        ("src/components/ok.ts", USES_SHARED),
        ("src/pages/page.ts", USES_THING),
    ])
}

#[test]
fn a_rule_with_files_fails_an_import_that_crosses_the_boundary() -> TestResult {
    let dir = boundary_project()?;
    let both = "import { old } from \"../legacy/old\";\nimport { thing } from \
                \"../features/x/thing\";\n\nexport function use(): string[] {\n  return [old, \
                thing()];\n}\n";
    write(dir.path(), &[("src/components/card.ts", both)])?;
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
    assert!(
        out.contains(
            "src/components/card.ts:2:1: '../features/x/thing' import is restricted from being used by a pattern."
        ),
        "{out}"
    );
    // The global restriction also applies to the files of the override.
    assert!(
        out.contains("src/components/card.ts:1:1: '../legacy/old' import is restricted"),
        "{out}"
    );
    // The allowed import in the same folder and the same import outside the folder pass.
    assert!(!out.contains("ok.ts"), "{out}");
    assert!(!out.contains("page.ts"), "{out}");
    Ok(())
}

#[test]
fn a_rule_with_files_passes_an_allowed_import() -> TestResult {
    let dir = boundary_project()?;
    assert_passes(&dir)
}

#[test]
fn a_rule_with_files_that_match_no_file_stops_the_run() -> TestResult {
    let dir = repository(&[("repoctl.toml", &boundary()), ("a.ts", CLEAN)])?;
    let text = check_cannot_run(dir.path())?;
    assert!(
        text.contains("the glob `src/components/**` matches no file"),
        "{text}"
    );
    Ok(())
}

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
