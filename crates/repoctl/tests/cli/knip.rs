//! Knip scope and entrypoint regression tests through the installed project tool.

use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;

use super::common::{
    TestResult, cached_npm_packages, check, commit_all, fix_output, git, link_dir, repoctl,
    repository, text, write,
};
use super::languages::typescript::project_files;

static VITE_PACKAGES: OnceLock<Result<PathBuf, String>> = OnceLock::new();
static TAILWIND_PACKAGES: OnceLock<Result<PathBuf, String>> = OnceLock::new();

const EXCEPTIONS: &str = r#"[[rules]]
tool = "knip"
key = "entry"
value = ["tools/run.js"]
reason = "Standalone maintenance command invoked outside package scripts."

[[rules]]
tool = "knip"
key = "ignoreBinaries"
value = ["task"]
reason = "Task is installed by mise, not npm."
"#;

fn project() -> Result<tempfile::TempDir, Box<dyn std::error::Error>> {
    let dir = repository(&project_files(&[
        (".gitignore", "node_modules\nbackend/.venv/\n"),
        (
            ".gitattributes",
            "vendor/** linguist-vendored\ngenerated/** linguist-generated\n",
        ),
        ("repoctl.toml", EXCEPTIONS),
        (
            "tools/run.js",
            "import { value } from '../generated/bridge.js';\nexport const result = value;\n",
        ),
        ("tools/shared.js", "export const value = 42;\n"),
        (
            "generated/bridge.js",
            "export { value } from '../tools/shared.js';\n",
        ),
        (
            "index.html",
            "<script type=\"module\" src=\"/tools/client.js\"></script>\n",
        ),
        (
            "tools/client.js",
            "export { clientValue } from './client-value.js';\n",
        ),
        ("tools/client-value.js", "export const clientValue = 9;\n"),
        ("unused.js", "export const unused = 1;\n"),
        ("literal/[item].js", "export const item = 2;\n"),
        ("vendor/unused.js", "export const vendor = 3;\n"),
        ("generated/unused.js", "export const generated = 4;\n"),
        (
            "backend/.venv/site/unused.js",
            "export const installed = 5;\n",
        ),
        (
            "app/package.json",
            "{\"name\":\"app\",\"private\":true,\"scripts\":{\"lint\":\"task lint\",\"other\":\"missing-command\"}}\n",
        ),
        ("app/index.js", "export { sum } from './used.js';\n"),
        ("app/used.js", "export const sum = 6;\n"),
        ("app/unused.js", "export const extra = 7;\n"),
    ]))?;
    let path = dir.path().join("package.json");
    let mut manifest: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
    manifest["devDependencies"]["vite"] = serde_json::json!("7.3.1");
    manifest["scripts"] = serde_json::json!({ "dev": "vite" });
    let manifest_text = serde_json::to_string_pretty(&manifest)?;
    std::fs::write(path, &manifest_text)?;
    let cached = cached_npm_packages(&VITE_PACKAGES, "knip-vite-packages", &manifest_text)?;
    link_dir(
        &cached.join("node_modules"),
        &dir.path().join("node_modules"),
    )?;
    Ok(dir)
}

#[test]
fn knip_reports_owned_unused_files_and_dependencies_but_not_excluded_files() -> TestResult {
    let dir = project()?;
    // Generate through the public command; the deliberate unused files must still fail.
    let generated = repoctl(dir.path(), &["fix"])?;
    assert_eq!(
        generated.status.code(),
        Some(1),
        "{}{}",
        text(&generated.stdout),
        text(&generated.stderr)
    );
    let manifest_path = dir.path().join("app/package.json");
    let mut manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&manifest_path)?)?;
    manifest["dependencies"] = serde_json::json!({ "is-number": "7.0.0" });
    std::fs::write(manifest_path, serde_json::to_string_pretty(&manifest)?)?;
    let output = Command::new("mise")
        .args([
            "x",
            "--",
            "npx",
            "--no",
            "--",
            "knip",
            "--no-progress",
            "-c",
            "knip.jsonc",
        ])
        .current_dir(dir.path())
        .env("MISE_TRUSTED_CONFIG_PATHS", std::env::temp_dir())
        .output()?;
    let out = text(&output.stdout) + &text(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{out}");
    for expected in [
        "unused.js",
        "literal/[item].js",
        "app/unused.js",
        "missing-command",
        "Unused dependencies",
        "is-number",
    ] {
        assert!(out.contains(expected), "{expected}: {out}");
    }
    let findings = out.split("Configuration hints").next().unwrap_or_default();
    for excluded in [
        "vendor/",
        "generated/",
        ".venv/",
        "tools/run.js",
        "tools/shared.js",
        "tools/client.js",
        "tools/client-value.js",
        "app/used.js",
        "\ntask ",
    ] {
        assert!(!findings.contains(excluded), "{excluded}: {out}");
    }
    let (_, checked) = check(dir.path())?;
    assert!(!checked.contains("knip.jsonc differs"), "{checked}");
    commit_all(dir.path())?;
    write(dir.path(), &[("new.js", "export const recent = 8;\n")])?;
    git(dir.path(), &["add", "new.js"])?;
    let staged = repoctl(dir.path(), &["check", "--staged"])?;
    let out = text(&staged.stdout);
    assert!(out.contains("knip.jsonc differs"), "{out}");
    Ok(())
}

#[test]
fn css_imports_keep_dependencies_and_the_fix_pass_removes_none() -> TestResult {
    let dir = repository(&project_files(&[
        (
            "postcss.config.mjs",
            "export default { plugins: { \"@tailwindcss/postcss\": {} } };\n",
        ),
        ("src/globals.css", "@import \"tailwindcss\";\n"),
        (
            "src/main.ts",
            "import \"./globals.css\";\nexport const main = 1;\n",
        ),
    ]))?;
    let path = dir.path().join("package.json");
    let mut manifest: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
    manifest["devDependencies"]["tailwindcss"] = serde_json::json!("4.1.18");
    manifest["devDependencies"]["@tailwindcss/postcss"] = serde_json::json!("4.1.18");
    manifest["devDependencies"]["is-number"] = serde_json::json!("7.0.0");
    let manifest_text = serde_json::to_string_pretty(&manifest)?;
    std::fs::write(&path, &manifest_text)?;
    let cached = cached_npm_packages(&TAILWIND_PACKAGES, "knip-tailwind-packages", &manifest_text)?;
    link_dir(
        &cached.join("node_modules"),
        &dir.path().join("node_modules"),
    )?;
    // The fix pass must fail on the unused file or dependency findings, not rewrite the manifest.
    let (_, checked) = fix_output(dir.path())?;
    let remaining = std::fs::read_to_string(&path)?;
    for kept in [
        "\"tailwindcss\"",
        "\"@tailwindcss/postcss\"",
        "\"is-number\"",
    ] {
        assert!(remaining.contains(kept), "{kept}: {remaining}");
    }
    assert!(checked.contains("is-number"), "{checked}");
    assert!(!checked.contains("tailwindcss  "), "{checked}");
    Ok(())
}
