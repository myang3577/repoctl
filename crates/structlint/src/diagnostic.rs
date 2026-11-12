use std::fmt;
use std::path::PathBuf;

/// A rule that a check enforces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rule {
    /// The file has too many lines.
    FileLength,
    /// The directory has too many entries.
    DirectorySize,
    /// A block of normal comments has too many lines.
    CommentBlock,
    /// A block of doc comments has too many lines.
    DocCommentBlock,
    /// A line that contains a comment is too wide.
    CommentWidth,
    /// A function has too many code lines.
    FunctionLength,
    /// A function has a cognitive complexity that is too high.
    CognitiveComplexity,
    /// The file has syntax that the parser cannot read.
    ParseError,
}

impl Rule {
    /// Returns the name that diagnostics print for this rule.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::FileLength => "file-length",
            Self::DirectorySize => "directory-size",
            Self::CommentBlock => "comment-block",
            Self::DocCommentBlock => "doc-comment-block",
            Self::CommentWidth => "comment-width",
            Self::FunctionLength => "function-length",
            Self::CognitiveComplexity => "cognitive-complexity",
            Self::ParseError => "parse-error",
        }
    }
}

impl fmt::Display for Rule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// One rule violation. `line` is 1-based and is `None` for a directory.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Diagnostic {
    /// The file or directory that violates the rule.
    pub path: PathBuf,
    /// The 1-based line of the violation, or `None` for a directory.
    pub line: Option<usize>,
    /// The rule that is violated.
    pub rule: Rule,
    /// A description of the violation that includes the limit.
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = self.path.display();
        match self.line {
            Some(line) => write!(f, "{path}:{line}: {}: {}", self.rule, self.message),
            None => write!(f, "{path}: {}: {}", self.rule, self.message),
        }
    }
}
