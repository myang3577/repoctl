use std::fmt;
use std::io;

/// Problems that stop repoctl with exit status 2. Each entry is one line of the report.
#[derive(Debug)]
pub(crate) struct Fatal(pub(crate) Vec<String>);

impl Fatal {
    pub(crate) fn one(message: impl Into<String>) -> Self {
        Self(vec![message.into()])
    }
}

impl fmt::Display for Fatal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.join("\nrepoctl: "))
    }
}

impl std::error::Error for Fatal {}

impl From<io::Error> for Fatal {
    fn from(error: io::Error) -> Self {
        Self::one(format!("cannot write output: {error}"))
    }
}

pub(crate) type Result<T> = std::result::Result<T, Fatal>;
