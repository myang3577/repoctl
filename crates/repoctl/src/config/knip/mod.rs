use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::error::{Fatal, Result};
use crate::exceptions::{FILE, Rule};

#[cfg(test)]
mod tests;

const HEADER: &str =
    "// repoctl generates this file. A manual edit fails `repoctl check`. Run `repoctl fix`.\n";
const EXTENSIONS: &[&str] = &["js", "mjs", "cjs", "jsx", "ts", "tsx", "mts", "cts"];
// Knip follows imports of an extension only when `project` lists a file with it.
// Plugins such as Tailwind compile CSS to find the dependencies it names.
const COMPILED_EXTENSIONS: &[&str] = &["css"];
const DEFAULT_ENTRY: &[&str] = &[
    "{index,cli,main}.{js,mjs,cjs,jsx,ts,tsx,mts,cts}!",
    "src/{index,cli,main}.{js,mjs,cjs,jsx,ts,tsx,mts,cts}!",
];

pub(super) fn render(rules: &[&Rule]) -> Result<String> {
    let mut config = json!({});
    for rule in rules {
        if config.get(&rule.key).is_some() {
            return Err(Fatal::one(format!(
                "{FILE}: [[rules]] knip {}: a key can be set one time",
                rule.key
            )));
        }
        config[&rule.key] = serde_json::to_value(&rule.value)
            .map_err(|error| Fatal::one(format!("cannot render knip: {error}")))?;
    }
    text(&config)
}

/// Restrict unused-file discovery, not the import graph. Imported dependencies must
/// still be resolved, even when they are outside the project file inventory.
pub(super) fn scope(
    base: &str,
    directory: &Path,
    files: &[PathBuf],
    generated: &HashSet<&Path>,
) -> Result<String> {
    let mut config = super::render_json::parse(base)
        .map_err(|error| Fatal::one(format!("cannot read generated knip config: {error}")))?;
    let entries = config
        .as_object_mut()
        .and_then(|object| object.remove("entry"));
    let packages: Vec<&Path> = files
        .iter()
        .filter(|path| path.file_name().is_some_and(|name| name == "package.json"))
        .filter_map(|path| path.parent())
        .filter(|path| path.starts_with(directory))
        .collect();
    // Group owned source/compiled files once in O(F * P) instead of scanning all files per package.
    let mut owned: BTreeMap<&Path, Vec<String>> = BTreeMap::new();
    for file in files.iter().filter(|file| source(file) || compiled(file)) {
        if let Some(package) = owner(file, &packages)
            && let Ok(relative) = file.strip_prefix(package)
        {
            owned.entry(package).or_default().push(pattern(relative));
        }
    }
    let mut workspaces = BTreeMap::new();
    for package in &packages {
        let project = owned.remove(package).unwrap_or_default();
        let mut workspace = json!({ "project": project });
        add_entries(&mut workspace, entries.as_ref(), package, &packages);
        let relative = package.strip_prefix(directory).unwrap_or(package);
        let name = if relative.as_os_str().is_empty() {
            ".".to_owned()
        } else {
            portable(relative)
        };
        if name.contains(['*', '?', '[', ']', '{', '}', '(', ')', '!', '\\']) {
            return Err(Fatal::one(format!(
                "Knip workspace `{name}` contains glob characters. Literal workspace names \
                 with these characters are not supported; rename the directory."
            )));
        }
        workspaces.insert(name, workspace);
    }
    config["workspaces"] = json!(workspaces);
    let allowed = files
        .iter()
        .filter(|file| !generated.contains(file.as_path()))
        .filter_map(|file| file.strip_prefix(directory).ok())
        .map(|file| format!("!{}", pattern(file)));
    config["ignore"] = json!(
        std::iter::once("**/*".to_owned())
            .chain(allowed)
            .collect::<Vec<_>>()
    );
    text(&config)
}

fn add_entries(workspace: &mut Value, entries: Option<&Value>, package: &Path, packages: &[&Path]) {
    let additional: Vec<String> = entries
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(Path::new)
        .filter(|file| owner(file, packages) == Some(package))
        .filter_map(|file| file.strip_prefix(package).ok())
        .map(pattern)
        .collect();
    if !additional.is_empty() {
        let entry: Vec<String> = DEFAULT_ENTRY
            .iter()
            .map(|value| (*value).to_owned())
            .chain(additional)
            .collect();
        workspace["entry"] = json!(entry);
    }
}

fn owner<'a>(file: &Path, packages: &[&'a Path]) -> Option<&'a Path> {
    packages
        .iter()
        .copied()
        .filter(|package| file.starts_with(package))
        .max_by_key(|package| package.components().count())
}

pub(crate) fn source(file: &Path) -> bool {
    file.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| EXTENSIONS.contains(&extension))
}

fn compiled(file: &Path) -> bool {
    file.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| COMPILED_EXTENSIONS.contains(&extension))
}

fn portable(path: &Path) -> String {
    path.iter()
        .map(|part| part.to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

fn pattern(path: &Path) -> String {
    let mut escaped = String::new();
    for character in portable(path).chars() {
        if "*?[]{}()!+@\\".contains(character) {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

fn text(config: &Value) -> Result<String> {
    let json = serde_json::to_string_pretty(config)
        .map_err(|error| Fatal::one(format!("cannot render knip: {error}")))?;
    Ok(format!("{HEADER}{json}\n"))
}
