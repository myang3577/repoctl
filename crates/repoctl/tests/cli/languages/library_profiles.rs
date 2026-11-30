//! Probes of the oxlint library profiles, each through the real tools. A fixture passes oxlint
//! when its package is a dependency, and fails the named rule when it is not.
//! The tests need the network for one shared package install.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use super::typescript::{CLEAN, project_files};
use crate::common::{TestResult, check, repoctl, repository, write};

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

/// One install of every package that a probe imports. Each project links to its `node_modules`.
fn packages() -> Result<&'static Path, String> {
    static DIRECTORY: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    DIRECTORY
        .get_or_init(|| {
            let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join("profile-packages");
            if !directory.join("node_modules/.package-lock.json").exists() {
                install(&directory).map_err(|error| error.to_string())?;
            }
            Ok(directory)
        })
        .as_deref()
        .map_err(Clone::clone)
}

fn install(directory: &Path) -> TestResult {
    std::fs::create_dir_all(directory)?;
    write(
        directory,
        &[
            ("package.json", MANIFEST),
            ("mise.toml", "[tools]\nnode = \"26.13.1\"\n"),
        ],
    )?;
    let status = Command::new("mise")
        .args(["x", "--", "npm", "install", "--no-audit", "--no-fund"])
        .current_dir(directory)
        .env("MISE_TRUSTED_CONFIG_PATHS", directory)
        .status()?;
    assert!(status.success(), "npm install");
    Ok(())
}

/// The output of `repoctl check` for a project with `files` that depends on `dependencies`. They
/// are peer dependencies, because `repoctl fix` removes an unused dependency.
pub(super) fn run(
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
    std::os::unix::fs::symlink(
        packages()?.join("node_modules"),
        dir.path().join("node_modules"),
    )?;
    // The tools can fail on the fixture. The fix writes the config before it runs them.
    repoctl(dir.path(), &["fix"])?;
    Ok(check(dir.path())?.1)
}

/// The fixture passes oxlint with `with`, and fails `message` with `without`.
fn probe(files: &[(&str, &str)], with: &[&str], without: &[&str], message: &str) -> TestResult {
    let out = run(files, with)?;
    assert!(out.contains("oxlint: passed\n"), "{out}");
    let out = run(files, without)?;
    assert!(out.contains("oxlint: failed\n"), "{out}");
    assert!(out.contains(message), "{out}");
    Ok(())
}

const PAGE: &str = "import type { ReactElement } from \"react\";\n\nexport default function Page(): \
                    ReactElement {\n  return <p>Hello</p>;\n}\n";

#[test]
fn next_allows_default_exports_in_app_router_special_files() -> TestResult {
    probe(
        &[
            ("src/app/page.tsx", PAGE),
            ("src/app/blog/not-found.tsx", PAGE),
        ],
        &["next", "react"],
        &["react"],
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
    let layout = "import type { ReactElement } from \"react\";\n\nexport const metadata = { title: \
                  \"Demo\" };\n\nexport default function Layout(): ReactElement {\n  return \
                  <p>Hello</p>;\n}\n";
    probe(
        &[("src/app/layout.tsx", layout)],
        &["next", "react"],
        &["react"],
        "Fast refresh only works when a file only exports components",
    )
}

#[test]
fn next_allows_segment_config_next_to_other_exports_in_a_route() -> TestResult {
    let route = "export const maxDuration = 30;\n\nexport function GET(): Response {\n  return \
                 Response.json({ ok: true });\n}\n";
    probe(
        &[("src/app/api/route.ts", route)],
        &["next"],
        &[],
        "Multiple named export declarations",
    )
}

#[test]
fn next_allows_the_config_export_next_to_the_proxy_function() -> TestResult {
    let proxy = "export function proxy(): Response {\n  return Response.json({ ok: true });\n}\n\nexport \
                 const config = { matcher: [\"/app\"] };\n";
    probe(
        &[("src/proxy.ts", proxy), ("middleware.ts", proxy)],
        &["next"],
        &[],
        "Multiple named export declarations",
    )
}

#[test]
fn next_allows_its_request_and_response_types_as_parameters() -> TestResult {
    let source = "import type { NextRequest } from \"next/server\";\nimport { NextResponse } from \
                  \"next/server\";\n\nfunction proxy(request: NextRequest): NextResponse {\n  \
                  return NextResponse.json({ url: request.url });\n}\n\nexport { proxy };\n";
    probe(
        &[("src/proxy.ts", source)],
        &["next"],
        &[],
        "Parameter should be a readonly type",
    )
}

#[test]
fn server_only_and_client_only_allow_the_bare_import() -> TestResult {
    let source = "import \"client-only\";\nimport \"server-only\";\n\nexport const value = 1;\n";
    probe(
        &[("src/guard.ts", source)],
        &["server-only", "client-only"],
        &[],
        "Imported module should be assigned",
    )
}

#[test]
fn drizzle_allows_null_for_a_sql_null() -> TestResult {
    let source = "const FIRST = 0;\n\nexport function firstOf(rows: readonly string[]): string | null {\n  \
                  return rows[FIRST] ?? null;\n}\n";
    probe(
        &[("src/row.ts", source)],
        &["drizzle-orm"],
        &[],
        "Do not use `null` literals",
    )
}

#[test]
fn drizzle_allows_its_database_transaction_and_sql_types_as_parameters() -> TestResult {
    let source = "import type { PgTransaction } from \"drizzle-orm/pg-core\";\nimport type { \
                  PostgresJsDatabase } from \"drizzle-orm/postgres-js\";\nimport type { SQL } from \
                  \"drizzle-orm\";\n\nfunction run(\n  database: PostgresJsDatabase,\n  \
                  tx: PgTransaction<never>,\n  query: SQL,\n): string {\n  return \
                  `${typeof database}${typeof tx}${typeof query}`;\n}\n\nexport { run };\n";
    probe(
        &[("src/dao.ts", source)],
        &["drizzle-orm"],
        &[],
        "Parameter should be a readonly type",
    )
}

#[test]
fn drizzle_allows_a_thenable_test_double_in_test_files_only() -> TestResult {
    let double = "export const builder = { then: (resolve: (rows: readonly number[]) => void): \
                  void => {\n    resolve([]);\n  } };\n";
    let files = [("src/builder.test.ts", double), ("src/builder.ts", double)];
    let out = run(&files, &["drizzle-orm"])?;
    assert!(
        out.contains("src/builder.ts:2:3: Do not add `then`"),
        "{out}"
    );
    assert!(!out.contains("src/builder.test.ts:"), "{out}");
    let out = run(&files, &[])?;
    assert!(
        out.contains("src/builder.test.ts:") && out.contains("Do not add `then`"),
        "{out}"
    );
    Ok(())
}

#[test]
fn motion_allows_a_react_pointer_event_forwarded_to_drag_controls() -> TestResult {
    let source = "import type { PointerEvent } from \"react\";\nimport { useDragControls } from \
                  \"motion/react\";\n\nfunction useDrag(): (event: PointerEvent) => void {\n  const \
                  controls = useDragControls();\n  return (event: PointerEvent): void => {\n    \
                  controls.start(event);\n  };\n}\n\nexport { useDrag };\n";
    probe(
        &[("src/drag.ts", source)],
        &["motion"],
        &[],
        "Parameter should be a readonly type",
    )
}

#[test]
fn motion_allows_its_drag_info_type_as_a_parameter() -> TestResult {
    let source = "import type { PanInfo } from \"motion/react\";\n\nexport type OnPan = (info: \
                  PanInfo) => void;\n";
    probe(
        &[("src/pan.ts", source)],
        &["motion"],
        &[],
        "Parameter should be a readonly type",
    )
}

const BACKGROUND: &str = "import { defineBackground } from \"wxt/utils/define-background\";\n\nexport \
                          default defineBackground(() => {\n  globalThis.console.info(\"ready\");\n});\n";

#[test]
fn wxt_allows_default_exports_in_entrypoint_files() -> TestResult {
    probe(
        &[
            ("src/entrypoints/background.ts", BACKGROUND),
            ("src/entrypoints/overlay/index.ts", BACKGROUND),
            ("entrypoints/unlisted.js", BACKGROUND),
        ],
        &["wxt"],
        &[],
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
    let overlay = "import { createRoot } from \"react-dom/client\";\n\nexport function mount(host: \
                   HTMLElement): void {\n  createRoot(host).render(<p>Hello</p>);\n}\n";
    let content = "import { defineContentScript } from \"wxt/utils/define-content-script\";\n\nimport { \
                   mount } from \"../lib/overlay\";\n\nexport default defineContentScript({\n  \
                   matches: [\"https://example.com/*\"],\n  main() {\n    const host = \
                   document.createElement(\"div\");\n    document.body.append(host);\n    \
                   mount(host);\n  },\n});\n";
    probe(
        &[
            ("src/entrypoints/content.ts", content),
            ("src/lib/overlay.tsx", overlay),
        ],
        &["wxt", "react"],
        &["react"],
        "Prefer named exports",
    )
}

#[test]
fn wxt_allows_the_content_script_context_as_a_parameter() -> TestResult {
    let source = "import type { ContentScriptContext } from \"wxt/utils/content-script-context\";\nimport { \
                  createShadowRootUi } from \"wxt/utils/content-script-ui/shadow-root\";\n\nasync \
                  function mount(ctx: ContentScriptContext): Promise<void> {\n  await \
                  createShadowRootUi(ctx, {\n    name: \"overlay\",\n    position: \"inline\",\n    \
                  onMount: () => \"mounted\",\n  });\n}\n\nexport { mount };\n";
    probe(
        &[("src/ui.ts", source)],
        &["wxt"],
        &[],
        "Parameter should be a readonly type",
    )
}

#[test]
fn the_shared_project_is_clean_without_a_profile() -> TestResult {
    let out = run(&[("src/index.ts", CLEAN)], &[])?;
    assert!(out.contains("oxlint: passed\n"), "{out}");
    Ok(())
}
