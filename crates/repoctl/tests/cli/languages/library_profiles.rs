//! Probes of the oxlint library profiles, each through the real tools. A fixture passes oxlint
//! when its package is a dependency, and fails the named rule when it is not.
//! The tests need the network for one shared package install.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::typescript::{CLEAN, project_files};
use crate::common::{TestResult, cached_npm_packages, fix_output, link_dir, repository};

const MANIFEST: &str = r#"{
  "name": "packages", "version": "1.0.0", "private": true, "type": "module",
  "dependencies": {
    "next": "16.4.2", "react": "19.3.1", "react-dom": "19.3.1", "drizzle-orm": "0.45.4",
    "motion": "14.4.0", "server-only": "0.0.1", "client-only": "0.0.1", "wxt": "0.21.4"
  },
  "devDependencies": {
    "typescript": "7.0.2", "knip": "6.45.1", "@types/react": "19.3.0", "@types/react-dom": "19.3.0", "@types/node": "24.19.2"
  }
}
"#;
const VERSIONS: &[(&str, &str)] = &[
    ("next", "16.4.2"),
    ("react", "19.3.1"),
    ("drizzle-orm", "0.45.4"),
    ("motion", "14.4.0"),
    ("server-only", "0.0.1"),
    ("client-only", "0.0.1"),
    ("wxt", "0.21.4"),
];
const TSCONFIG: &str = r#"{
  "compilerOptions": {
    "target": "esnext", "module": "preserve", "moduleResolution": "bundler", "jsx": "react-jsx",
    "lib": ["dom", "esnext"], "types": [], "strict": true, "noEmit": true, "skipLibCheck": true,
    "verbatimModuleSyntax": true
  },
  "include": ["src"]
}
"#;

const PAGE: &str = "import type { ReactElement } from \"react\";\n\nexport default function Page(): \
                    ReactElement {\n  return <p>Hello</p>;\n}\n";
const LAYOUT: &str = "import type { ReactElement } from \"react\";\n\nexport const metadata = { \
                      title: \"Demo\" };\n\nexport default function Layout(): ReactElement {\n  \
                      return <p>Hello</p>;\n}\n";
const ROUTE: &str = "export const maxDuration = 30;\n\nexport function GET(): Response {\n  return \
                     Response.json({ ok: true });\n}\n";
const PROXY: &str = "export function proxy(): Response {\n  return Response.json({ ok: true });\n}\n\nexport \
                     const config = { matcher: [\"/app\"] };\n";
const NEXT_TYPES: &str = "import type { NextRequest } from \"next/server\";\nimport { NextResponse } \
                          from \"next/server\";\n\nfunction proxy(request: NextRequest): \
                          NextResponse {\n  return NextResponse.json({ url: request.url });\n}\n\nexport \
                          { proxy };\n";
const GUARD: &str = "import \"client-only\";\nimport \"server-only\";\n\nexport const value = 1;\n";
const DRIZZLE_NULL: &str = "const FIRST = 0;\n\nexport function firstOf(rows: readonly string[]): \
                            string | null {\n  return rows[FIRST] ?? null;\n}\n";
const DRIZZLE_TYPES: &str = "import type { PgTransaction } from \"drizzle-orm/pg-core\";\nimport \
                             type { PostgresJsDatabase } from \"drizzle-orm/postgres-js\";\nimport \
                             type { SQL } from \"drizzle-orm\";\n\nfunction run(\n  database: \
                             PostgresJsDatabase,\n  tx: PgTransaction<never>,\n  query: SQL,\n): \
                             string {\n  return `${typeof database}${typeof tx}${typeof query}`;\n}\n\nexport \
                             { run };\n";
const DRIZZLE_THENABLE: &str = "export const builder = { then: (resolve: (rows: readonly number[]) \
                                => void): void => {\n    resolve([]);\n  } };\n";
const MOTION_DRAG: &str = "import type { PointerEvent } from \"react\";\nimport { useDragControls } \
                           from \"motion/react\";\n\nfunction useDrag(): (event: PointerEvent) => \
                           void {\n  const controls = useDragControls();\n  return (event: \
                           PointerEvent): void => {\n    controls.start(event);\n  };\n}\n\nexport \
                           { useDrag };\n";
const MOTION_PAN: &str = "import type { PanInfo } from \"motion/react\";\n\nexport type OnPan = \
                          (info: PanInfo) => void;\n";
const BACKGROUND: &str = "import { defineBackground } from \"wxt/utils/define-background\";\n\nexport \
                          default defineBackground(() => {\n  globalThis.console.info(\"ready\");\n});\n";
const WXT_OVERLAY: &str = "import { createRoot } from \"react-dom/client\";\n\nexport function \
                           mount(host: HTMLElement): void {\n  createRoot(host).render(<p>Hello</p>);\n}\n";
const WXT_CONTENT: &str = "import { defineContentScript } from \"wxt/utils/define-content-script\";\n\nimport \
                           { mount } from \"../lib/overlay\";\n\nexport default defineContentScript({\n  \
                           matches: [\"https://example.com/*\"],\n  main() {\n    const host = \
                           document.createElement(\"div\");\n    document.body.append(host);\n    \
                           mount(host);\n  },\n});\n";
const WXT_UI: &str = "import type { ContentScriptContext } from \"wxt/utils/content-script-context\";\nimport \
                      { createShadowRootUi } from \"wxt/utils/content-script-ui/shadow-root\";\n\nasync \
                      function mount(ctx: ContentScriptContext): Promise<void> {\n  await \
                      createShadowRootUi(ctx, {\n    name: \"overlay\",\n    position: \"inline\",\n    \
                      onMount: () => \"mounted\",\n  });\n}\n\nexport { mount };\n";

/// One install of every package that a probe imports. Each project links to its `node_modules`.
fn packages() -> Result<&'static Path, Box<dyn std::error::Error>> {
    static DIRECTORY: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    cached_npm_packages(&DIRECTORY, "profile-packages", MANIFEST)
}

/// The output of `repoctl fix` (which ends with the final check) for a project with `files` that
/// depends on `dependencies`. They are peer dependencies, because `repoctl fix` removes unused
/// dependencies.
fn run(
    files: &[(&str, &str)],
    dependencies: &[&str],
) -> Result<String, Box<dyn std::error::Error>> {
    let listed: Vec<String> = VERSIONS
        .iter()
        .filter(|(name, _)| dependencies.contains(name))
        .map(|(name, version)| format!("\"{name}\": \"{version}\""))
        .collect();
    let manifest = format!(
        "{{\n  \"name\": \"demo\",\n  \"version\": \"1.0.0\",\n  \"private\": true,\n  \"type\": \
         \"module\",\n  \"peerDependencies\": {{ {} }},\n  \"devDependencies\": {{ \"typescript\": \
         \"7.0.2\", \"knip\": \"6.45.1\" }}\n}}\n",
        listed.join(", ")
    );
    let mut all = project_files(&[("package.json", &manifest), ("tsconfig.json", TSCONFIG)]);
    all.retain(|(name, _)| *name != "src/index.ts" || files.iter().all(|(own, _)| own != name));
    all.extend_from_slice(files);
    let dir = repository(&all)?;
    link_dir(
        &packages()?.join("node_modules"),
        &dir.path().join("node_modules"),
    )?;
    // The tools can fail on the fixture. The fix writes the config and runs the final check.
    Ok(fix_output(dir.path())?.1)
}

fn cached_run(
    slot: &'static OnceLock<Result<String, String>>,
    files: &[(&str, &str)],
    dependencies: &[&str],
) -> Result<&'static str, Box<dyn std::error::Error>> {
    match slot.get_or_init(|| run(files, dependencies).map_err(|error| error.to_string())) {
        Ok(out) => Ok(out),
        Err(error) => Err(error.clone().into()),
    }
}

const NEXT_FILES: &[(&str, &str)] = &[
    ("src/app/page.tsx", PAGE),
    ("src/app/blog/not-found.tsx", PAGE),
    ("src/app/layout.tsx", LAYOUT),
    ("src/app/api/route.ts", ROUTE),
    ("src/proxy.ts", PROXY),
    ("middleware.ts", PROXY),
    ("src/proxy-types.ts", NEXT_TYPES),
];
const DRIZZLE_FILES: &[(&str, &str)] = &[
    ("src/row.ts", DRIZZLE_NULL),
    ("src/dao.ts", DRIZZLE_TYPES),
    ("src/builder.test.ts", DRIZZLE_THENABLE),
];
const MOTION_FILES: &[(&str, &str)] = &[("src/drag.ts", MOTION_DRAG), ("src/pan.ts", MOTION_PAN)];
const WXT_FILES: &[(&str, &str)] = &[
    ("src/entrypoints/background.ts", BACKGROUND),
    ("src/entrypoints/overlay/index.ts", BACKGROUND),
    ("entrypoints/unlisted.js", BACKGROUND),
    ("src/entrypoints/content.ts", WXT_CONTENT),
    ("src/lib/overlay.tsx", WXT_OVERLAY),
    ("src/ui.ts", WXT_UI),
];

fn next_with() -> Result<&'static str, Box<dyn std::error::Error>> {
    static OUT: OnceLock<Result<String, String>> = OnceLock::new();
    cached_run(&OUT, NEXT_FILES, &["next", "react"])
}

fn drizzle_with() -> Result<&'static str, Box<dyn std::error::Error>> {
    static OUT: OnceLock<Result<String, String>> = OnceLock::new();
    cached_run(&OUT, DRIZZLE_FILES, &["drizzle-orm"])
}

fn motion_with() -> Result<&'static str, Box<dyn std::error::Error>> {
    static OUT: OnceLock<Result<String, String>> = OnceLock::new();
    cached_run(&OUT, MOTION_FILES, &["motion"])
}

fn wxt_with() -> Result<&'static str, Box<dyn std::error::Error>> {
    static OUT: OnceLock<Result<String, String>> = OnceLock::new();
    cached_run(&OUT, WXT_FILES, &["wxt", "react"])
}

fn without_profiles() -> Result<&'static str, Box<dyn std::error::Error>> {
    static OUT: OnceLock<Result<String, String>> = OnceLock::new();
    let mut files = Vec::new();
    for group in [
        NEXT_FILES,
        &[("src/guard.ts", GUARD)],
        DRIZZLE_FILES,
        MOTION_FILES,
        WXT_FILES,
    ] {
        files.extend_from_slice(group);
    }
    cached_run(&OUT, &files, &["react"])
}

/// Asserts that `profile_out` passed oxlint and that `without_profiles()` fails every listed file
/// with `message`.
fn assert_probe(profile_out: &str, files: &[&str], message: &str) -> TestResult {
    assert!(profile_out.contains("oxlint: passed\n"), "{profile_out}");
    let baseline = without_profiles()?;
    assert!(baseline.contains("oxlint: failed\n"), "{baseline}");
    for file in files {
        let matched = baseline
            .lines()
            .any(|line| line.contains(&format!("{file}:")) && line.contains(message));
        assert!(matched, "{file}: {message}\n{baseline}");
    }
    Ok(())
}

#[test]
fn next_allows_default_exports_in_app_router_special_files() -> TestResult {
    assert_probe(
        next_with()?,
        &["src/app/page.tsx", "src/app/blog/not-found.tsx"],
        "Prefer named exports",
    )
}

#[test]
fn next_keeps_the_default_export_rule_for_other_files() -> TestResult {
    let out = run(&[("src/app/card.tsx", PAGE)], &["next", "react"])?;
    assert!(
        out.contains("src/app/card.tsx:3:8: Prefer named exports"),
        "{out}"
    );
    Ok(())
}

#[test]
fn next_allows_metadata_and_segment_config_exports_in_a_layout() -> TestResult {
    assert_probe(
        next_with()?,
        &["src/app/layout.tsx"],
        "Fast refresh only works when a file only exports components",
    )
}

#[test]
fn next_allows_segment_config_next_to_other_exports_in_a_route() -> TestResult {
    assert_probe(
        next_with()?,
        &["src/app/api/route.ts"],
        "Multiple named export declarations",
    )
}

#[test]
fn next_allows_the_config_export_next_to_the_proxy_function() -> TestResult {
    assert_probe(
        next_with()?,
        &["src/proxy.ts", "middleware.ts"],
        "Multiple named export declarations",
    )
}

#[test]
fn next_allows_its_request_and_response_types_as_parameters() -> TestResult {
    assert_probe(
        next_with()?,
        &["src/proxy-types.ts"],
        "Parameter should be a readonly type",
    )
}

#[test]
fn server_only_and_client_only_allow_the_bare_import() -> TestResult {
    let out = run(&[("src/guard.ts", GUARD)], &["server-only", "client-only"])?;
    assert_probe(
        &out,
        &["src/guard.ts"],
        "Imported module should be assigned",
    )
}

#[test]
fn drizzle_allows_null_for_a_sql_null() -> TestResult {
    assert_probe(
        drizzle_with()?,
        &["src/row.ts"],
        "Do not use `null` literals",
    )
}

#[test]
fn drizzle_allows_its_database_transaction_and_sql_types_as_parameters() -> TestResult {
    assert_probe(
        drizzle_with()?,
        &["src/dao.ts"],
        "Parameter should be a readonly type",
    )
}

#[test]
fn drizzle_allows_a_thenable_test_double_in_test_files_only() -> TestResult {
    let out = run(
        &[
            ("src/builder.test.ts", DRIZZLE_THENABLE),
            ("src/builder.ts", DRIZZLE_THENABLE),
        ],
        &["drizzle-orm"],
    )?;
    assert!(
        out.contains("src/builder.ts:2:3: Do not add `then`"),
        "{out}"
    );
    assert!(!out.contains("src/builder.test.ts:"), "{out}");
    assert_probe(
        drizzle_with()?,
        &["src/builder.test.ts"],
        "Do not add `then`",
    )
}

#[test]
fn motion_allows_a_react_pointer_event_forwarded_to_drag_controls() -> TestResult {
    assert_probe(
        motion_with()?,
        &["src/drag.ts"],
        "Parameter should be a readonly type",
    )
}

#[test]
fn motion_allows_its_drag_info_type_as_a_parameter() -> TestResult {
    assert_probe(
        motion_with()?,
        &["src/pan.ts"],
        "Parameter should be a readonly type",
    )
}

#[test]
fn wxt_allows_default_exports_in_entrypoint_files() -> TestResult {
    assert_probe(
        wxt_with()?,
        &[
            "src/entrypoints/background.ts",
            "src/entrypoints/overlay/index.ts",
            "entrypoints/unlisted.js",
        ],
        "Prefer named exports",
    )
}

#[test]
fn wxt_keeps_the_default_export_rule_for_other_files() -> TestResult {
    let files = [
        ("src/lib/background.ts", BACKGROUND),
        ("src/entrypoints/lib/helper.ts", BACKGROUND),
        ("src/entrypoints/popup.tsx", BACKGROUND),
        ("src/entrypoints/background.ts", BACKGROUND),
    ];
    let out = run(&files, &["wxt"])?;
    assert!(
        out.contains("src/lib/background.ts:3:8: Prefer named exports"),
        "{out}"
    );
    assert!(
        out.contains("src/entrypoints/lib/helper.ts:3:8: Prefer named exports"),
        "{out}"
    );
    assert!(
        out.contains("src/entrypoints/popup.tsx:3:8: Prefer named exports"),
        "{out}"
    );
    assert!(!out.contains("src/entrypoints/background.ts:"), "{out}");
    Ok(())
}

#[test]
fn wxt_allows_a_content_script_entrypoint_that_renders_react_from_another_file() -> TestResult {
    assert_probe(
        wxt_with()?,
        &["src/entrypoints/content.ts"],
        "Prefer named exports",
    )
}

#[test]
fn wxt_allows_the_content_script_context_as_a_parameter() -> TestResult {
    assert_probe(
        wxt_with()?,
        &["src/ui.ts"],
        "Parameter should be a readonly type",
    )
}

#[test]
fn the_shared_project_is_clean_without_a_profile() -> TestResult {
    let out = run(&[("src/index.ts", CLEAN)], &[])?;
    assert!(out.contains("oxlint: passed\n"), "{out}");
    Ok(())
}
