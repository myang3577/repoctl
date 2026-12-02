//! oxfmt, oxlint, tsc, and knip on TypeScript and JavaScript, each through the real tool.
//! The tests with `node_modules` need the network for the package install.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use crate::common::{
    TestResult, cached_npm_packages, check, check_cannot_run, clone_settled, fix_output, fixed,
    link_dir, repoctl, repository, settled, write,
};

static BASE_PACKAGES: OnceLock<Result<PathBuf, String>> = OnceLock::new();
static VITEST_PACKAGES: OnceLock<Result<PathBuf, String>> = OnceLock::new();
static SETTLED_BASE_PROJECT: OnceLock<Result<tempfile::TempDir, String>> = OnceLock::new();

pub(crate) const CLEAN: &str = "export function add(left: number, right: number): number {\n  return left + \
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
const SAFETY_API: &str = r#"export function readPointCount(element: Element): number {
  return Number(element.getAttribute("data-point-count"));
}

export function provided(value: string | undefined): boolean {
  return arguments.length === 1 && value === undefined;
}

export const explicitMissing = provided(undefined);
"#;
const SAFETY_TEST: &str = r#"import { expect, it, vi } from "vitest";
import { explicitMissing, provided, readPointCount } from "./index";

it("keeps call arguments meaningful", () => {
  const draw = vi.fn();
  draw(1, 2);
  expect(draw).toHaveBeenCalled();
});

it("keeps numeric truthiness meaningful", () => {
  const mask = 2;
  expect(mask).toBeTruthy();
});

it("reads state and creates a result on each mock call", () => {
  const state = { location: vi.fn(), pathname: "before" };
  state.location.mockImplementation(() => ({ pathname: state.pathname }));
  expect(state.location()).toStrictEqual({ pathname: "before" });
  state.pathname = "after";
  expect(state.location()).toStrictEqual({ pathname: "after" });
  expect(state.location()).not.toBe(state.location());
});

it("preserves the missing attribute conversion", () => {
  const element = { dataset: {}, getAttribute: () => null };
  expect(readPointCount(element)).toBe(0);
});

it("keeps an explicit missing argument", () => {
  expect(explicitMissing).toBe(true);
  expect(provided(undefined)).toBe(true);
});
"#;

pub(crate) fn project_files<'a>(extra: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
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

fn assert_project_command(directory: &Path, args: &[&str]) -> TestResult {
    let output = Command::new("mise")
        .args(["x", "--"])
        .args(args)
        .current_dir(directory)
        .env("MISE_TRUSTED_CONFIG_PATHS", std::env::temp_dir())
        .output()?;
    assert!(
        output.status.success(),
        "{}{}",
        crate::common::text(&output.stdout),
        crate::common::text(&output.stderr)
    );
    Ok(())
}

/// Shared `node_modules` for the base `PACKAGE` (`typescript` and `knip`), installed once per
/// test binary run to avoid repeating `npm install` across tests.
fn base_packages() -> Result<&'static Path, Box<dyn std::error::Error>> {
    cached_npm_packages(&BASE_PACKAGES, "ts-base-packages", PACKAGE)
}

/// A project with `base_packages` linked at `node_modules`.
fn linked_project(extra: &[(&str, &str)]) -> Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    let dir = repository(&project_files(extra))?;
    link_dir(
        &base_packages()?.join("node_modules"),
        &dir.path().join("node_modules"),
    )?;
    Ok(dir)
}

/// A project with the packages installed and the generated files written. Calls with no
/// extra files copy a cached settled template instead of re-running `repoctl fix`.
fn settled_project(
    extra: &[(&str, &str)],
) -> Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    if extra.is_empty() {
        let dir = clone_settled(&SETTLED_BASE_PROJECT, Some("node_modules"), || {
            linked_project(&[])
        })?;
        link_dir(
            &base_packages()?.join("node_modules"),
            &dir.path().join("node_modules"),
        )?;
        return Ok(dir);
    }
    let dir = linked_project(extra)?;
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
fn a_library_profile_is_in_the_generated_config_only_when_the_package_is_a_dependency() -> TestResult
{
    let manifest = PACKAGE.replace("\"knip\"", "\"three\": \"0.170.0\", \"knip\"");
    let with_three = repository(&project_files(&[("package.json", &manifest)]))?;
    let without = repository(&project_files(&[]))?;
    let modules = base_packages()?.join("node_modules");
    for dir in [&with_three, &without] {
        link_dir(&modules, &dir.path().join("node_modules"))?;
        // The tools can fail on the project. The fix writes the config before it runs them.
        repoctl(dir.path(), &["fix"])?;
    }
    let config =
        |dir: &tempfile::TempDir| std::fs::read_to_string(dir.path().join(".oxlintrc.json"));
    assert!(config(&with_three)?.contains("\"AnimationAction\""));
    assert!(!config(&without)?.contains("AnimationAction"));
    // The generated file depends on the dependency set, so a new dependency is drift.
    write(without.path(), &[("package.json", &manifest)])?;
    let (_, out) = check(without.path())?;
    assert!(
        out.contains(".oxlintrc.json differs from the generated file of oxlint"),
        "{out}"
    );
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
fn lint_fixes_are_formatted_before_the_final_check() -> TestResult {
    let source = "export function label(value) {\n  if (typeof value === \"string\") return \"yes\";\n  return \"no\";\n}\n";
    let dir = repository(&[("main.js", source)])?;
    fixed(dir.path())?;
    let changed = std::fs::read_to_string(dir.path().join("main.js"))?;
    assert!(
        changed.contains("if (typeof value === \"string\") {\n    return \"yes\";\n  }"),
        "{changed}"
    );
    let (code, out) = check(dir.path())?;
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("oxfmt: passed"), "{out}");
    fixed(dir.path())?;
    assert_eq!(
        std::fs::read_to_string(dir.path().join("main.js"))?,
        changed
    );
    Ok(())
}

#[test]
fn fix_preserves_semantics_and_types_but_check_reports_the_rules() -> TestResult {
    let source = SAFETY_TEST;
    let dir = repository(&project_files(&[
        ("src/safety.test.js", source),
        ("src/index.ts", SAFETY_API),
    ]))?;
    let manifest = dir.path().join("package.json");
    let mut package: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&manifest)?)?;
    package["devDependencies"]["vitest"] = serde_json::json!("5.0.5");
    let manifest_text = serde_json::to_string_pretty(&package)?;
    std::fs::write(manifest, &manifest_text)?;
    let cached = cached_npm_packages(&VITEST_PACKAGES, "ts-vitest-packages", &manifest_text)?;
    link_dir(
        &cached.join("node_modules"),
        &dir.path().join("node_modules"),
    )?;
    assert_project_command(dir.path(), &["npx", "--no", "--", "tsc", "--noEmit"])?;
    let tests = ["npx", "--no", "--", "vitest", "run", "src/safety.test.js"];
    assert_project_command(dir.path(), &tests)?;
    let output = repoctl(dir.path(), &["fix"])?;
    let out = crate::common::text(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{out}");
    let changed = std::fs::read_to_string(dir.path().join("src/safety.test.js"))?;
    assert_eq!(changed, source);
    for rule in [
        "vitest(consistent-test-it)",
        "vitest(prefer-called-with)",
        "vitest(prefer-strict-boolean-matchers)",
        "vitest(prefer-mock-return-shorthand)",
        "unicorn(prefer-dom-node-dataset)",
        "unicorn(no-useless-undefined)",
    ] {
        assert!(out.contains(rule), "{rule}: {out}");
    }
    assert_eq!(
        std::fs::read_to_string(dir.path().join("src/index.ts"))?,
        SAFETY_API
    );
    assert!(out.contains("tsc: passed"), "{out}");
    assert_project_command(dir.path(), &tests)?;
    let again = repoctl(dir.path(), &["fix"])?;
    assert_eq!(again.status.code(), Some(1));
    assert_eq!(
        std::fs::read_to_string(dir.path().join("src/safety.test.js"))?,
        changed
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("src/index.ts"))?,
        SAFETY_API
    );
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
    let dir = linked_project(&[])?;
    let (code, out) = fix_output(dir.path())?;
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
    let dir = linked_project(&[("src/unused.ts", "export const unused = 1;\n")])?;
    let (code, out) = fix_output(dir.path())?;
    assert_eq!(code, Some(1), "{out}");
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
    let out = crate::common::text(&output.stdout);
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

pub(crate) fn assert_passes(dir: &tempfile::TempDir) -> TestResult {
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
