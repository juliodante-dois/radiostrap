//! umu-launcher (Proton) runner.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::display::DisplayBackend;

use super::{Runner, build_command, wineserver_for};

/// Runs programs with `umu-run`.
pub struct Umu {
    bin: PathBuf,
    prefix: PathBuf,
    base_env: Vec<(String, String)>,
    user_env: BTreeMap<String, String>,
    display: DisplayBackend,
    /// Proton install whose `files/bin/wine` can serve stdio directly, when one was found.
    proton_dir: Option<PathBuf>,
}

/// Proton directory holding `files/bin/wine`: `configured` itself, else the newest
/// `GE-Proton*` under `search_dir` (Steam's `compatibilitytools.d`, where umu installs it).
fn find_proton(configured: Option<&Path>, search_dir: &Path) -> Option<PathBuf> {
    let usable = |dir: &Path| dir.join("files/bin/wine").is_file();
    if let Some(dir) = configured {
        return usable(dir).then(|| dir.to_path_buf());
    }
    std::fs::read_dir(search_dir)
        .ok()?
        .filter_map(std::result::Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("GE-Proton"))
        .map(|entry| entry.path())
        .filter(|dir| usable(dir))
        .max_by_key(|dir| std::fs::metadata(dir).and_then(|m| m.modified()).ok())
}

impl Umu {
    /// Create an umu runner for `prefix`.
    #[must_use]
    pub fn new(
        bin: PathBuf,
        prefix: PathBuf,
        proton_path: Option<PathBuf>,
        user_env: BTreeMap<String, String>,
        display: DisplayBackend,
    ) -> Self {
        let search_dir = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".local/share")))
            .unwrap_or_default()
            .join("Steam/compatibilitytools.d");
        let proton_dir = find_proton(proton_path.as_deref(), &search_dir);
        let proton = proton_path.map_or_else(
            || "GE-Proton".to_owned(),
            |path| path.to_string_lossy().into_owned(),
        );
        let mut base_env = vec![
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
        ];
        base_env.extend(display.env(true));
        Self {
            bin,
            prefix,
            base_env,
            user_env,
            display,
            proton_dir,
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
        build_command(
            &self.bin,
            args,
            &self.base_env,
            &self.user_env,
            self.display.unset(),
        )
    }

    /// `umu-run` (`runinprefix` and `run` alike) drops stdin, so protocol servers bypass it and
    /// run Proton's own `wine` in the same prefix; it joins the wineserver Studio already uses.
    fn stdio_command(&self, args: &[OsString]) -> Command {
        let Some(dir) = &self.proton_dir else {
            log::warn!(
                "Proton directory not found; stdio through umu-run may not work (set runner.proton_path)"
            );
            return self.command(args);
        };
        let libs = ["files/lib", "files/lib64"].map(|sub| dir.join(sub));
        let mut command = build_command(
            &dir.join("files/bin/wine"),
            args,
            &self.base_env,
            &self.user_env,
            self.display.unset(),
        );
        if let Ok(joined) = std::env::join_paths(libs) {
            command.env("LD_LIBRARY_PATH", joined);
        }
        command
    }

    fn kill_command(&self) -> Command {
        // unverified: host `wineserver -k` on a Proton prefix may mismatch the Proton build.
        build_command(
            &wineserver_for(Path::new("wineserver")),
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
    fn finds_newest_usable_proton() {
        let dir = tempfile::tempdir().unwrap();
        let make = |name: &str, with_wine: bool| {
            let bin = dir.path().join(name).join("files/bin");
            std::fs::create_dir_all(&bin).unwrap();
            if with_wine {
                std::fs::write(bin.join("wine"), "").unwrap();
            }
            dir.path().join(name)
        };
        make("GE-Proton9-1", false);
        let good = make("GE-Proton10-2", true);
        make("Other", true);
        assert_eq!(find_proton(None, dir.path()), Some(good.clone()));
        assert_eq!(find_proton(Some(&good), dir.path()), Some(good));
        assert_eq!(
            find_proton(Some(&dir.path().join("nope")), dir.path()),
            None
        );
    }

    #[test]
    fn command_env_and_program() {
        let umu = Umu::new(
            "/usr/bin/umu-run".into(),
            "/p".into(),
            None,
            BTreeMap::new(),
            DisplayBackend::Wayland,
        );
        let cmd = umu.command(&[]);
        assert_eq!(cmd.get_program(), "/usr/bin/umu-run");
        let env: BTreeMap<_, _> = cmd.get_envs().collect();
        assert_eq!(
            env.get(std::ffi::OsStr::new("PROTONPATH")),
            Some(&Some("GE-Proton".as_ref()))
        );
        assert_eq!(
            env.get(std::ffi::OsStr::new("PROTON_ENABLE_WAYLAND")),
            Some(&Some("1".as_ref()))
        );
        assert!(cmd.get_envs().any(|(k, v)| k == "DISPLAY" && v.is_none()));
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
