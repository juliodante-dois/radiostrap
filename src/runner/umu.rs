//! umu-launcher (Proton) runner.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{Runner, build_command, wineserver_for};

/// Runs programs with `umu-run`.
pub struct Umu {
    bin: PathBuf,
    prefix: PathBuf,
    base_env: Vec<(String, String)>,
    user_env: BTreeMap<String, String>,
}

impl Umu {
    /// Create an umu runner for `prefix`.
    #[must_use]
    pub fn new(
        bin: PathBuf,
        prefix: PathBuf,
        proton_path: Option<PathBuf>,
        user_env: BTreeMap<String, String>,
    ) -> Self {
        let proton = proton_path.map_or_else(
            || "GE-Proton".to_owned(),
            |path| path.to_string_lossy().into_owned(),
        );
        let base_env = vec![
            (
                "WINEPREFIX".to_owned(),
                prefix.to_string_lossy().into_owned(),
            ),
            ("GAMEID".to_owned(), "umu-roblox-studio".to_owned()),
            ("PROTONPATH".to_owned(), proton),
            ("STORE".to_owned(), "none".to_owned()),
            (
                "WINEDLLOVERRIDES".to_owned(),
                super::DLL_OVERRIDES.to_owned(),
            ),
            // Proton ships DXVK, so Edge's ANGLE can use Vulkan.
            (
                "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS".to_owned(),
                "--in-process-gpu --use-angle=vulkan".to_owned(),
            ),
        ];
        Self {
            bin,
            prefix,
            base_env,
            user_env,
        }
    }
}

impl Runner for Umu {
    fn kind(&self) -> &'static str {
        "umu"
    }

    fn binary(&self) -> &Path {
        &self.bin
    }

    fn local_app_data(&self) -> PathBuf {
        // Proton prefixes always use the `steamuser` account.
        self.prefix.join("drive_c/users/steamuser/AppData/Local")
    }

    fn command(&self, args: &[OsString]) -> Command {
        build_command(&self.bin, args, &self.base_env, &self.user_env)
    }

    fn kill_command(&self) -> Command {
        // unverified: host `wineserver -k` on a Proton prefix may mismatch the Proton build.
        build_command(
            &wineserver_for(Path::new("wineserver")),
            &[OsString::from("-k")],
            &self.base_env,
            &self.user_env,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_env_and_program() {
        let umu = Umu::new(
            "/usr/bin/umu-run".into(),
            "/p".into(),
            None,
            BTreeMap::new(),
        );
        let cmd = umu.command(&[]);
        assert_eq!(cmd.get_program(), "/usr/bin/umu-run");
        let env: BTreeMap<_, _> = cmd.get_envs().collect();
        assert_eq!(
            env.get(std::ffi::OsStr::new("PROTONPATH")),
            Some(&Some("GE-Proton".as_ref()))
        );
        assert_eq!(
            env.get(std::ffi::OsStr::new("STORE")),
            Some(&Some("none".as_ref()))
        );
        assert_eq!(
            umu.local_app_data(),
            Path::new("/p/drive_c/users/steamuser/AppData/Local")
        );
    }
}
