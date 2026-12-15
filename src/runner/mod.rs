//! Compatibility layer: the single seam between Radiostrap and Wine/Proton.

mod umu;
mod wine;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

pub use umu::Umu;
pub use wine::Wine;

use crate::config::{Config, RunnerKind};
use crate::error::{Error, Result};
use crate::paths::{Dirs, find_in_path};

/// Disable Mono/Gecko prompts and host menu entries (same set Vinegar uses).
pub(crate) const DLL_OVERRIDES: &str = "winemenubuilder.exe,mscoree,mshtml=";

/// Something that can run Windows programs inside the Radiostrap prefix.
pub trait Runner {
    /// Short runner name (`wine` or `umu`).
    fn kind(&self) -> &'static str;
    /// Runner executable.
    fn binary(&self) -> &Path;
    /// Host path of the prefix's `%LOCALAPPDATA%`.
    fn local_app_data(&self) -> PathBuf;
    /// Build a command running `args` (program and its arguments) in the prefix.
    fn command(&self, args: &[OsString]) -> Command;
    /// Build a command for a stdio protocol server that must keep stdin/stdout intact.
    ///
    /// Defaults to [`Runner::command`]; runners whose launcher breaks stdio override it.
    fn stdio_command(&self, args: &[OsString]) -> Command {
        self.command(args)
    }
    /// Build a command that stops every process in the prefix.
    fn kill_command(&self) -> Command;
}

/// Build a command with base env first and user env last (user wins).
pub(crate) fn build_command(
    program: &Path,
    args: &[OsString],
    base_env: &[(String, String)],
    user_env: &BTreeMap<String, String>,
    unset: &[&str],
) -> Command {
    let mut command = Command::new(program);
    command.args(args);
    command.envs(base_env.iter().map(|(k, v)| (k, v)));
    command.envs(user_env);
    // After the user env: the display backend decides which sockets the process may see.
    for name in unset {
        command.env_remove(name);
    }
    command
}

/// `wineserver` next to `wine_bin` when it has a directory, else from `PATH`.
pub(crate) fn wineserver_for(wine_bin: &Path) -> PathBuf {
    match wine_bin.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir.join("wineserver"),
        _ => PathBuf::from("wineserver"),
    }
}

/// Current user name as Wine sees it.
fn user_name() -> String {
    ["USER", "LOGNAME"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|v| !v.is_empty()))
        .unwrap_or_else(|| "user".to_owned())
}

/// First line of radiowine's `share/radiowine/build-info` next to `binary`, when it is a radiowine
/// build.
#[must_use]
pub fn radiowine_info(binary: &Path) -> Option<String> {
    let info = binary
        .parent()?
        .parent()?
        .join("share/radiowine/build-info");
    let text = std::fs::read_to_string(info).ok()?;
    text.lines()
        .next()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
}

/// Choose a runner according to `config`.
///
/// # Errors
/// Returns [`Error::Runner`] when no suitable runner is installed.
pub fn select(config: &Config, dirs: &Dirs) -> Result<Box<dyn Runner>> {
    select_with(config, dirs, &user_name(), find_in_path)
}

/// [`select`] with injectable `PATH` lookup and user name.
///
/// # Errors
/// Returns [`Error::Runner`] when no suitable runner is installed.
pub fn select_with(
    config: &Config,
    dirs: &Dirs,
    user: &str,
    lookup: impl Fn(&str) -> Option<PathBuf>,
) -> Result<Box<dyn Runner>> {
    let runner = &config.runner;
    // Renderer env first, user `[env]` on top.
    let display = config.studio.display;
    let mut env = config.studio.renderer.env(&dirs.cache());
    env.extend(config.env.clone());
    let umu = || runner.umu_bin.clone().or_else(|| lookup("umu-run"));
    let radiowine = || Some(dirs.radiowine_wine()).filter(|path| path.is_file());
    let wine = || {
        runner
            .wine_bin
            .clone()
            .or_else(radiowine)
            .or_else(|| lookup("wine"))
    };
    let make_umu = |bin| -> Box<dyn Runner> {
        Box::new(Umu::new(
            bin,
            dirs.prefix(),
            runner.proton_path.clone(),
            env.clone(),
            display,
        ))
    };
    let make_wine = |bin| -> Box<dyn Runner> {
        Box::new(Wine::new(
            bin,
            dirs.prefix(),
            user.to_owned(),
            env.clone(),
            display,
        ))
    };
    let missing = |what: &str| {
        Error::Runner(format!(
            "{what} not found; install it or set runner.{what}_bin"
        ))
    };
    match runner.kind {
        RunnerKind::Umu => umu().map(make_umu).ok_or_else(|| missing("umu")),
        RunnerKind::Wine => wine().map(make_wine).ok_or_else(|| missing("wine")),
        RunnerKind::Auto => radiowine()
            .map(make_wine)
            .or_else(|| umu().map(make_umu))
            .or_else(|| wine().map(make_wine))
            .ok_or_else(|| Error::Runner("no wine or umu-run found; install one".to_owned())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup_only(names: &'static [&'static str]) -> impl Fn(&str) -> Option<PathBuf> {
        move |name| {
            names
                .contains(&name)
                .then(|| PathBuf::from("/usr/bin").join(name))
        }
    }

    #[test]
    fn auto_prefers_umu_then_wine() {
        let dirs = Dirs::under(Path::new("/t"));
        let cfg = Config::default();
        let both = select_with(&cfg, &dirs, "u", lookup_only(&["umu-run", "wine"])).unwrap();
        assert_eq!(both.kind(), "umu");
        let wine = select_with(&cfg, &dirs, "u", lookup_only(&["wine"])).unwrap();
        assert_eq!(wine.kind(), "wine");
        assert!(select_with(&cfg, &dirs, "u", lookup_only(&[])).is_err());
    }

    #[test]
    fn auto_prefers_installed_radiowine() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(tmp.path());
        let wine = dirs.radiowine_wine();
        std::fs::create_dir_all(wine.parent().unwrap()).unwrap();
        std::fs::write(&wine, "").unwrap();
        let cfg = Config::default();
        let picked = select_with(&cfg, &dirs, "u", lookup_only(&["umu-run", "wine"])).unwrap();
        assert_eq!(picked.kind(), "wine");
        assert_eq!(picked.binary(), wine);
        assert_eq!(radiowine_info(&wine), None);
        let info = wine
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("share/radiowine");
        std::fs::create_dir_all(&info).unwrap();
        std::fs::write(info.join("build-info"), "wine-11.23-r1 patches:0001\n").unwrap();
        assert_eq!(
            radiowine_info(&wine).as_deref(),
            Some("wine-11.23-r1 patches:0001")
        );
    }
}
