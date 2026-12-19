use std::{fmt, io};
use theo_io::ExportError;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    Invalid {
        path: String,
        why: String,
    },
    Syntax {
        path: String,
        line: usize,
        column: usize,
        why: String,
    },
    Limit {
        resource: &'static str,
        max: usize,
    },
    Export(ExportError),
    Io(io::Error),
}

impl Error {
    pub(crate) fn syntax(path: String, error: &serde_json::Error) -> Self {
        Self::Syntax {
            path: if path == "." || path.is_empty() {
                "look".into()
            } else {
                path.chars().take(160).collect()
            },
            line: error.line(),
            column: error.column(),
            why: error.to_string().chars().take(512).collect(),
        }
    }
    pub fn invalid(path: impl Into<String>, why: impl Into<String>) -> Self {
        Self::Invalid {
            path: path.into(),
            why: why.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid { path, why } => write!(f, "{path}: {why}"),
            Self::Syntax { path, why, .. } => write!(f, "{path}: {why}"),
            Self::Limit { resource, max } => write!(f, "{resource} limit is {max}"),
            Self::Export(e) => e.fmt(f),
            Self::Io(e) => e.fmt(f),
        }
    }
}
impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Export(e) => Some(e),
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}
impl From<ExportError> for Error {
    fn from(e: ExportError) -> Self {
        Self::Export(e)
    }
}
impl From<png::EncodingError> for Error {
    fn from(e: png::EncodingError) -> Self {
        match e {
            png::EncodingError::IoError(io) => Self::Io(io),
            e => Self::Io(io::Error::other(e)),
        }
    }
}
