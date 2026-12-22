//! XDG directory resolution and PATH lookup.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use crate::error::{Error, IoContext, Result};

/// Radiostrap directories.
#[derive(Debug, Clone)]
pub struct Dirs {
    /// Config directory (`$XDG_CONFIG_HOME/radiostrap`).
    pub config: PathBuf,
    /// Data directory (`$XDG_DATA_HOME/radiostrap`).
    pub data: PathBuf,
    /// State directory (`$XDG_STATE_HOME/radiostrap`).
    pub state: PathBuf,
    /// Desktop entries directory (`$XDG_DATA_HOME/applications`).
    pub applications: PathBuf,
    /// Scalable app icons directory (`$XDG_DATA_HOME/icons/hicolor/scalable/apps`).
    pub icons: PathBuf,
}

impl Dirs {
    /// Resolve directories from the process environment.
    ///
    /// # Errors
    /// Returns [`Error::Config`] when neither the XDG variable nor `HOME` is set.
    pub fn from_env() -> Result<Self> {
        Self::from_lookup(|name| std::env::var_os(name))
    }

    /// Resolve directories using a custom variable lookup (testable).
    ///
    /// # Errors
    /// Returns [`Error::Config`] when neither the XDG variable nor `HOME` is set.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<OsString>) -> Result<Self> {
        let base = |xdg: &str, home_suffix: &str| -> Result<PathBuf> {
            if let Some(value) = lookup(xdg).filter(|v| Path::new(v).is_absolute()) {
                return Ok(PathBuf::from(value));
            }
            let home = lookup("HOME")
                .filter(|v| !v.is_empty())
                .ok_or_else(|| Error::Config {
                    path: PathBuf::from(format!("${xdg}")),
                    message: format!("neither ${xdg} nor $HOME is set; set one of them"),
                })?;
            Ok(Path::new(&home).join(home_suffix))
        };
        let data_home = base("XDG_DATA_HOME", ".local/share")?;
        Ok(Self {
            config: base("XDG_CONFIG_HOME", ".config")?.join("radiostrap"),
            data: data_home.join("radiostrap"),
            state: base("XDG_STATE_HOME", ".local/state")?.join("radiostrap"),
            applications: data_home.join("applications"),
            icons: data_home.join("icons/hicolor/scalable/apps"),
        })
    }

    /// Place all directories under `root` (for tests).
    #[must_use]
    pub fn under(root: &Path) -> Self {
        Self {
            config: root.join("config"),
            data: root.join("data"),
            state: root.join("state"),
            applications: root.join("applications"),
            icons: root.join("icons"),
        }
    }

    /// Config file path.
    #[must_use]
    pub fn config_file(&self) -> PathBuf {
        self.config.join("config.toml")
    }

    /// Wine prefix path.
    #[must_use]
    pub fn prefix(&self) -> PathBuf {
        self.data.join("prefix")
    }

    /// Download cache path.
    #[must_use]
    pub fn downloads(&self) -> PathBuf {
        self.data.join("downloads")
    }

    /// Cache directory (DXVK state cache).
    #[must_use]
    pub fn cache(&self) -> PathBuf {
        self.data.join("cache")
    }

    /// Generated shell wrapper that AI clients run as the MCP server command.
    #[must_use]
    pub fn mcp_wrapper(&self) -> PathBuf {
        self.data.join("studio-mcp")
    }

    /// `wine` of the active radiowine build: the per-user install
    /// (`$XDG_DATA_HOME/radiowine/current/bin/wine`), else the system install
    /// (`/opt/radiowine/current/bin/wine`) when that exists.
    #[must_use]
    pub fn radiowine_wine(&self) -> PathBuf {
        let user = self
            .data
            .with_file_name("radiowine")
            .join("current/bin/wine");
        let system = PathBuf::from("/opt/radiowine/current/bin/wine");
        if !user.is_file() && system.is_file() {
            return system;
        }
        user
    }

    /// Log directory path.
    #[must_use]
    pub fn logs(&self) -> PathBuf {
        self.state.join("logs")
    }

    /// File recording the installed Studio version.
    #[must_use]
    pub fn current_version_file(&self) -> PathBuf {
        self.data.join("current-version")
    }
}

/// Path of the running radiostrap executable, resolved once.
///
/// `cli::run` calls this at startup: after a self-update replaces the file, Linux reports the
/// old path with a ` (deleted)` suffix.
///
/// # Errors
/// Returns an I/O error when the path cannot be determined.
pub fn executable() -> Result<PathBuf> {
    static EXECUTABLE: LazyLock<io::Result<PathBuf>> = LazyLock::new(std::env::current_exe);
    EXECUTABLE
        .as_ref()
        .cloned()
        .map_err(|error| io::Error::new(error.kind(), error.to_string()))
        .io_context("locating radiostrap executable")
}

/// Find an executable named `name` in `PATH`.
#[must_use]
pub fn find_in_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xdg_wins_then_home_fallback() {
        let dirs = Dirs::from_lookup(|name| match name {
            "XDG_CONFIG_HOME" => Some("/x/cfg".into()),
            "HOME" => Some("/home/u".into()),
            _ => None,
        })
        .unwrap();
        assert_eq!(dirs.config, Path::new("/x/cfg/radiostrap"));
        assert_eq!(dirs.data, Path::new("/home/u/.local/share/radiostrap"));
        assert_eq!(dirs.state, Path::new("/home/u/.local/state/radiostrap"));
        assert_eq!(
            dirs.applications,
            Path::new("/home/u/.local/share/applications")
        );
    }

    #[test]
    fn missing_home_is_config_error() {
        assert!(matches!(
            Dirs::from_lookup(|_| None),
            Err(Error::Config { .. })
        ));
    }

    #[test]
    fn under_roots_everything() {
        let dirs = Dirs::under(Path::new("/t"));
        assert_eq!(dirs.prefix(), Path::new("/t/data/prefix"));
        assert_eq!(dirs.logs(), Path::new("/t/state/logs"));
        assert_eq!(dirs.config_file(), Path::new("/t/config/config.toml"));
    }
}
