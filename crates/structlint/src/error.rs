use std::fmt;
use std::io;
use std::path::PathBuf;

/// An error that stops a check run.
#[derive(Debug)]
pub enum Error {
    /// A path could not be walked.
    #[cfg(feature = "walk")]
    Walk(ignore::Error),
    /// A file could not be read as UTF-8 text.
    Read {
        /// The file that could not be read.
        path: PathBuf,
        /// The cause.
        source: io::Error,
    },
    /// The extension of the file is not a supported language.
    UnsupportedLanguage(PathBuf),
    /// A tree-sitter grammar could not be loaded.
    Grammar(tree_sitter::LanguageError),
    /// The parser stopped before it produced a tree.
    Parse,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            #[cfg(feature = "walk")]
            Self::Walk(error) => write!(f, "cannot walk path: {error}"),
            Self::Read { path, source } => write!(f, "cannot read {}: {source}", path.display()),
            Self::UnsupportedLanguage(path) => {
                write!(f, "unsupported language: {}", path.display())
            }
            Self::Grammar(error) => write!(f, "cannot load grammar: {error}"),
            Self::Parse => f.write_str("parser stopped before it produced a tree"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            #[cfg(feature = "walk")]
            Self::Walk(error) => Some(error),
            Self::Read { source, .. } => Some(source),
            Self::UnsupportedLanguage(_) | Self::Parse => None,
            Self::Grammar(error) => Some(error),
        }
    }
}
