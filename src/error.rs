//! Crate-wide error type. Every message names the path, URL or command involved.

use std::io;
use std::path::PathBuf;

/// Errors produced by Radiostrap.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Filesystem or process I/O failure.
    #[error("{context}: {source}")]
    Io {
        /// What was being done, including the path or command.
        context: String,
        /// Underlying error.
        source: io::Error,
    },
    /// HTTP request failure.
    #[error("request to {url} failed: {message}")]
    Http {
        /// Requested URL.
        url: String,
        /// Failure description.
        message: String,
    },
    /// Zip archive failure.
    #[error("{context}: {source}")]
    Zip {
        /// Archive being processed.
        context: String,
        /// Underlying error.
        source: zip::result::ZipError,
    },
    /// Invalid or unreadable configuration or environment.
    #[error("{}: {message}", path.display())]
    Config {
        /// Config file or environment source.
        path: PathBuf,
        /// What is wrong.
        message: String,
    },
    /// Wine/Proton runner problem.
    #[error("{0}")]
    Runner(String),
    /// Install/update/launch problem.
    #[error("{0}")]
    Deploy(String),
    /// Bad command line.
    #[error("{0}")]
    Usage(String),
}

/// Result alias for Radiostrap.
pub type Result<T> = std::result::Result<T, Error>;

/// Attach context to an [`io::Result`].
pub trait IoContext<T> {
    /// Convert the I/O error into [`Error::Io`] with `what` as context.
    ///
    /// # Errors
    /// Returns [`Error::Io`] when `self` is an error.
    fn io_context(self, what: impl Into<String>) -> Result<T>;
}

impl<T> IoContext<T> for io::Result<T> {
    fn io_context(self, what: impl Into<String>) -> Result<T> {
        self.map_err(|source| Error::Io {
            context: what.into(),
            source,
        })
    }
}
