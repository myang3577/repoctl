//! The pre-commit hook.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::Path;

use crate::error::{Fatal, Result};
use crate::files;

/// The content of the hook.
const HOOK: &str = "#!/bin/sh\nexec repoctl check --staged\n";

/// Writes the pre-commit hook to the path that Git uses, relative to the current directory.
/// Prints what happened. A different hook is an error and stays unchanged.
pub(crate) fn install(out: &mut impl Write) -> Result<()> {
    let path = files::hook_path()?;
    let shown = path.display();
    match fs::read(&path) {
        Ok(existing) if existing == HOOK.as_bytes() => {
            ensure_executable(&path)
                .map_err(|error| Fatal::one(format!("cannot update {shown}: {error}")))?;
            writeln!(out, "The pre-commit hook is already installed: {shown}")?;
        }
        Ok(_) => {
            return Err(Fatal::one(format!(
                "{shown} exists and is a different hook. repoctl does not change it. Move it \
                 away, or add `repoctl check --staged` to it, and run the command again."
            )));
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {
            create(&path).map_err(|error| Fatal::one(format!("cannot write {shown}: {error}")))?;
            writeln!(out, "Installed the pre-commit hook: {shown}")?;
        }
        Err(error) => return Err(Fatal::one(format!("cannot read {shown}: {error}"))),
    }
    Ok(())
}

fn create(path: &Path) -> std::io::Result<()> {
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)?;
    }
    let mut options = OpenOptions::new();
    // `create_new` fails if another process made the file in the meantime.
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o755);
    options.open(path)?.write_all(HOOK.as_bytes())?;
    ensure_executable(path)
}

#[cfg(unix)]
fn ensure_executable(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mode = fs::metadata(path)?.permissions().mode();
    if mode & 0o111 == 0 {
        fs::set_permissions(path, fs::Permissions::from_mode(mode | 0o755))?;
    }
    Ok(())
}

#[cfg(not(unix))]
fn ensure_executable(_path: &Path) -> std::io::Result<()> {
    Ok(())
}
