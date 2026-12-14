//! Shared state handed to every command.

use crate::config::Config;
use crate::http::Http;
use crate::paths::Dirs;

/// Directories, configuration and HTTP client.
pub struct Context {
    /// Resolved directories.
    pub dirs: Dirs,
    /// Loaded configuration.
    pub config: Config,
    /// HTTP client.
    pub http: Http,
    /// Log file of this session, when it could be created.
    pub session_log: Option<std::path::PathBuf>,
}
