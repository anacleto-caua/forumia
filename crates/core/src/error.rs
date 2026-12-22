use std::path::PathBuf;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    /// A post or config file that can't be read as the format.
    #[error("{path}: {msg}")]
    Parse { path: PathBuf, msg: String },
    /// A post that parses but breaks a rule of the format.
    #[error("{0}")]
    Invalid(String),
    #[error("no post with id {0}")]
    NotFound(String),
    #[error("no .forum folder here or in any parent folder (run `forum init`)")]
    NoForum,
    #[error("git: {0}")]
    Git(String),
    #[error("{0}")]
    Query(String),
}

impl Error {
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Error::Io { path: path.into(), source }
    }
}
