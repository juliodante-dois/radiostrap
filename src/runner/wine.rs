//! Plain Wine runner.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::display::DisplayBackend;

use super::{Runner, build_command, wineserver_for};

/// Runs programs with the `wine` binary.
pub struct Wine {
    bin: PathBuf,
    prefix: PathBuf,
    user: String,
    base_env: Vec<(String, String)>,
    user_env: BTreeMap<String, String>,
    display: DisplayBackend,
}

impl Wine {
    /// Create a Wine runner for `prefix`.
    #[must_use]
    pub fn new(
        bin: PathBuf,
        prefix: PathBuf,
        user: String,
        user_env: BTreeMap<String, String>,
        display: DisplayBackend,
    ) -> Self {
        let mut base_env = vec![
            (
                "WINEPREFIX".to_owned(),
                prefix.to_string_lossy().into_owned(),
            ),
            ("WINEDEBUG".to_owned(), "-all".to_owned()),
            ("WINEARCH".to_owned(), "win64".to_owned()),
            (
                "WINEDLLOVERRIDES".to_owned(),
                super::DLL_OVERRIDES.to_owned(),
            ),
        ];
        base_env.extend(display.env(false));
        Self {
            bin,
            prefix,
            user,
            base_env,
            user_env,
            display,
        }
    }
}

impl Runner for Wine {
    fn kind(&self) -> &'static str {
        "wine"
    }

    fn binary(&self) -> &Path {
        &self.bin
    }

    fn local_app_data(&self) -> PathBuf {
        self.prefix
            .join("drive_c/users")
            .join(&self.user)
            .join("AppData/Local")
    }

    fn command(&self, args: &[OsString]) -> Command {
        build_command(
            &self.bin,
            args,
            &self.base_env,
            &self.user_env,
            self.display.unset(),
        )
    }

    fn kill_command(&self) -> Command {
        build_command(
            &wineserver_for(&self.bin),
            &[OsString::from("-k")],
            &self.base_env,
            &self.user_env,
            self.display.unset(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_env_and_program() {
        let user_env = BTreeMap::from([("WINEDEBUG".to_owned(), "err+all".to_owned())]);
        let wine = Wine::new(
            "/usr/bin/wine".into(),
            "/p".into(),
            "bob".into(),
            user_env,
            DisplayBackend::Xwayland,
        );
        let cmd = wine.command(&[OsString::from("a.exe")]);
        assert_eq!(cmd.get_program(), "/usr/bin/wine");
        let env: BTreeMap<_, _> = cmd.get_envs().collect();
        assert_eq!(
            env.get(std::ffi::OsStr::new("WINEPREFIX")),
            Some(&Some("/p".as_ref()))
        );
        assert_eq!(
            env.get(std::ffi::OsStr::new("WINEDEBUG")),
            Some(&Some("err+all".as_ref()))
        );
        assert_eq!(
            wine.local_app_data(),
            Path::new("/p/drive_c/users/bob/AppData/Local")
        );
        assert_eq!(wine.kill_command().get_program(), "/usr/bin/wineserver");
    }
}
