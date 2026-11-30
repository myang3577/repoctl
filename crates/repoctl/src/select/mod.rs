//! Selection: which tools run, and which files each tool gets.

mod layouts;
mod markers;

#[cfg(test)]
mod markers_tests;
#[cfg(test)]
mod tests;

use std::collections::{BTreeSet, HashMap, HashSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use globset::GlobSet;

use crate::error::Result;
use crate::exceptions::Exceptions;
use crate::tools::{AllowSupport, Markers, Scope, TOOLS, Tool, cached_pairs, compile_pair};

/// A tool with the files that selected it.
pub(crate) struct Selection<'a> {
    pub(crate) tool: &'a Tool,
    /// The files of the tool, in the order of the file list. For a `Directory` tool these
    /// are the files that selected it.
    pub(crate) files: Vec<PathBuf>,
    /// The globs of the tool that matched at least one file, in the order of the tool.
    pub(crate) matched: Vec<&'static str>,
    /// The directories of a `Directory` tool, relative to the root. The root is the
    /// empty path. Empty for other tools.
    pub(crate) directories: Vec<PathBuf>,
    /// The arguments that follow the check command in each directory: the ones of the layout
    /// rules of the tool, then the ones of the `allow` entries of the directory. It has one
    /// entry for each of `directories`, and it is empty for other tools.
    pub(crate) arguments: Vec<Vec<String>>,
}

impl Selection<'_> {
    /// The paths of the generated config file of the tool, relative to the root: one
    /// in the root, or one in each directory of a `Directory` tool.
    pub(crate) fn config_files(&self) -> Vec<PathBuf> {
        let Some(config) = &self.tool.config else {
            return Vec::new();
        };
        match self.tool.scope {
            Scope::Directory { .. } => self
                .directories
                .iter()
                .map(|directory| directory.join(config.path))
                .collect(),
            _ => vec![PathBuf::from(config.path)],
        }
    }
}

#[cfg(test)]
impl<'a> Selection<'a> {
    /// A selection of a `Directory` tool in `directories`, with no files and no layout
    /// arguments.
    pub(crate) fn in_directories(tool: &'a Tool, directories: &[&str]) -> Self {
        Self {
            tool,
            files: Vec::new(),
            matched: Vec::new(),
            directories: directories.iter().map(PathBuf::from).collect(),
            arguments: directories.iter().map(|_| Vec::new()).collect(),
        }
    }
}

/// Selects each tool that has at least one file in `listed` that matches its globs. The
/// result is in the order of `tools`. `listed` is the full file list, or the staged
/// files. `all` is the full file list: a `Whole` tool gets all its matching files, and the
/// marker directories of a `Directory` tool come from it, because a staged list rarely
/// has the marker. A `Directory` tool runs in a marker directory when a listed file inside
/// it matches the globs of the tool, and the deepest marker directory owns the file.
/// The generated config files of all tools are not matched, so a tool is never selected
/// for its own config file. A file that matches the excludes of a tool, or that a `skip`
/// entry names for a tool, is not a file of that tool.
pub(crate) fn select<'a>(
    tools: &'a [Tool],
    listed: &[PathBuf],
    all: &[PathBuf],
    root: &Path,
    exceptions: &Exceptions,
) -> Result<Vec<Selection<'a>>> {
    let generated = GeneratedSet::new(tools);
    let cached = std::ptr::eq(tools, TOOLS)
        .then(compiled_static_tools)
        .transpose()?;
    let mut marker_cache: HashMap<Markers, Vec<PathBuf>> = HashMap::new();
    let mut selections = Vec::new();
    for (index, tool) in tools.iter().enumerate() {
        let owned_globs;
        let (globs, excludes) = if let Some(list) = cached {
            (&list[index].0, list[index].1.as_ref())
        } else {
            owned_globs = compile_tool(tool)?;
            (&owned_globs.0, owned_globs.1.as_ref())
        };
        let context = Context {
            listed,
            all,
            root,
            exceptions,
            generated: &generated,
        };
        if let Some(selection) = select_one(tool, globs, excludes, &context, &mut marker_cache)? {
            selections.push(selection);
        }
    }
    Ok(selections)
}

struct Context<'a> {
    listed: &'a [PathBuf],
    all: &'a [PathBuf],
    root: &'a Path,
    exceptions: &'a Exceptions,
    generated: &'a GeneratedSet<'a>,
}

fn select_one<'a>(
    tool: &'a Tool,
    globs: &GlobSet,
    excludes: Option<&GlobSet>,
    context: &Context<'_>,
    marker_cache: &mut HashMap<Markers, Vec<PathBuf>>,
) -> Result<Option<Selection<'a>>> {
    let (mut selected, mut matched) = match_files(tool, globs, excludes, context.listed, context);
    if selected.is_empty() {
        return Ok(None);
    }
    let (mut directories, mut arguments) = (Vec::new(), Vec::new());
    match &tool.scope {
        Scope::Files | Scope::Repository => {}
        Scope::Whole => {
            if !std::ptr::eq(context.listed, context.all) {
                (selected, matched) = match_files(tool, globs, excludes, context.all, context);
            }
        }
        Scope::Directory { markers } => {
            let found = cached_markers(*markers, context.all, context.root, marker_cache)?;
            let owned = Owned {
                found,
                selected: &selected,
                all: context.all,
            };
            (directories, arguments) =
                with_arguments(tool, &owned, context.root, context.exceptions)?;
            let accepted: HashSet<&Path> = directories.iter().map(PathBuf::as_path).collect();
            let before = selected.len();
            selected.retain(|file| accepted.contains(owner(found, file)));
            if selected.len() != before {
                matched = matched_indices(globs, &selected);
            }
        }
    }
    if selected.is_empty() {
        return Ok(None);
    }
    Ok(Some(Selection {
        tool,
        files: selected,
        matched: matched.into_iter().map(|index| tool.globs[index]).collect(),
        directories,
        arguments,
    }))
}

fn match_files(
    tool: &Tool,
    globs: &GlobSet,
    excludes: Option<&GlobSet>,
    files: &[PathBuf],
    context: &Context<'_>,
) -> (Vec<PathBuf>, BTreeSet<usize>) {
    let mut selected = Vec::new();
    let mut matched = BTreeSet::new();
    for file in files {
        let hits = globs.matches(file);
        if !hits.is_empty()
            && excludes.is_none_or(|ex| !ex.is_match(file))
            && !context.generated.contains(file)
            && !context.exceptions.skipped(tool.name, file)
        {
            matched.extend(hits);
            selected.push(file.clone());
        }
    }
    (selected, matched)
}

fn cached_markers<'c>(
    markers: Markers,
    all: &[PathBuf],
    root: &Path,
    cache: &'c mut HashMap<Markers, Vec<PathBuf>>,
) -> Result<&'c [PathBuf]> {
    if let std::collections::hash_map::Entry::Vacant(entry) = cache.entry(markers) {
        entry.insert(markers::directories(&markers, all, root)?);
    }
    Ok(cache.get(&markers).map_or(&[], Vec::as_slice))
}

fn matched_indices(globs: &GlobSet, files: &[PathBuf]) -> BTreeSet<usize> {
    let mut matched = BTreeSet::new();
    for file in files {
        matched.extend(globs.matches(file));
    }
    matched
}

/// Precomputed lookup of generated config paths and directory-scoped config file names.
struct GeneratedSet<'a> {
    exact: HashSet<&'a Path>,
    dir_names: HashSet<&'a OsStr>,
}

impl<'a> GeneratedSet<'a> {
    fn new(tools: &'a [Tool]) -> Self {
        let mut exact = HashSet::new();
        let mut dir_names = HashSet::new();
        for tool in tools {
            let Some(config) = &tool.config else { continue };
            let path = Path::new(config.path);
            match tool.scope {
                Scope::Directory { .. } => {
                    if let Some(name) = path.file_name() {
                        dir_names.insert(name);
                    }
                }
                _ => {
                    exact.insert(path);
                }
            }
        }
        Self { exact, dir_names }
    }

    fn contains(&self, file: &Path) -> bool {
        self.exact.contains(file)
            || file
                .file_name()
                .is_some_and(|name| self.dir_names.contains(name))
    }
}

/// The file lists that give the directories of a `Directory` tool.
struct Owned<'a> {
    /// The marker directories of the tool.
    found: &'a [PathBuf],
    /// The listed files of the tool.
    selected: &'a [PathBuf],
    /// The full file list.
    all: &'a [PathBuf],
}

/// The marker directories that own a selected file and that a layout rule of the tool accepts,
/// each with its arguments: the ones of the layout rule, then the ones of the `allow` entries
/// of the directory. A layout is a property of the module, so it uses all files.
fn with_arguments(
    tool: &Tool,
    owned: &Owned<'_>,
    root: &Path,
    exceptions: &Exceptions,
) -> Result<(Vec<PathBuf>, Vec<Vec<String>>)> {
    let active = owners(owned.found, owned.selected);
    let mut by_dir: HashMap<&Path, Vec<&Path>> = HashMap::new();
    if !tool.layouts.is_empty() {
        for file in owned.all {
            let dir = owner(owned.found, file);
            by_dir.entry(dir).or_default().push(file.as_path());
        }
    }
    let mut directories = Vec::new();
    let mut arguments = Vec::new();
    for directory in active {
        let files = by_dir
            .get(directory.as_path())
            .map_or(&[][..], Vec::as_slice);
        let Some(layout) = layouts::choose(tool.layouts, &directory, files, root)? else {
            continue;
        };
        let mut chosen: Vec<String> = layout.iter().map(|&argument| argument.to_owned()).collect();
        if tool.allow == Some(AllowSupport::Deptry) {
            chosen.extend(exceptions.package_arguments(tool.name, &directory));
        }
        directories.push(directory);
        arguments.push(chosen);
    }
    Ok((directories, arguments))
}

/// The deepest marker directory that contains `file`. Files outside all marker
/// directories have the empty path as their owner.
fn owner<'a>(found: &'a [PathBuf], file: &Path) -> &'a Path {
    found
        .iter()
        .filter(|directory| file.starts_with(directory))
        .max_by_key(|directory| directory.components().count())
        .map_or_else(|| Path::new(""), PathBuf::as_path)
}

/// The marker directories that own at least one of `files`, in the order of `found`.
fn owners(found: &[PathBuf], files: &[PathBuf]) -> Vec<PathBuf> {
    let used: HashSet<&Path> = files
        .iter()
        .filter(|file| found.iter().any(|directory| file.starts_with(directory)))
        .map(|file| owner(found, file))
        .collect();
    found
        .iter()
        .filter(|directory| used.contains(directory.as_path()))
        .cloned()
        .collect()
}

fn compiled_static_tools() -> Result<&'static [(GlobSet, Option<GlobSet>)]> {
    static CACHE: OnceLock<Vec<(GlobSet, Option<GlobSet>)>> = OnceLock::new();
    cached_pairs(&CACHE, TOOLS, compile_tool)
}

fn compile_tool(tool: &Tool) -> Result<(GlobSet, Option<GlobSet>)> {
    let context = format!("invalid glob in the table entry of {}", tool.name);
    compile_pair(tool.globs, tool.excludes, &context)
}
