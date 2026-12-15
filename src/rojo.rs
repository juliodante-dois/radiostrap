//! Install Rojo's Studio plugin into the prefix (`rojo plugin install` cannot find Studio on Linux).

use std::fs::{self, File};
use std::io::Read;
use std::path::PathBuf;
use std::process::Command;

use serde::Deserialize;

use crate::context::Context;
use crate::deploy::{self, download};
use crate::error::{Error, IoContext, Result};
use crate::http::Http;
use crate::paths::{Dirs, find_in_path};
use crate::runner::Runner;

/// File name Rojo's own CLI uses for the installed plugin.
pub const PLUGIN_FILE: &str = "RojoManagedPlugin.rbxm";
/// GitHub API endpoint of the latest Rojo release.
pub const LATEST_URL: &str = "https://api.github.com/repos/rojo-rbx/rojo/releases/latest";
/// First bytes of a binary Roblox model file.
const RBXM_MAGIC: &[u8; 8] = b"<roblox!";

/// Download URL of the plugin for Rojo `version` (no leading `v`).
#[must_use]
pub fn plugin_url(version: &str) -> String {
    format!("https://github.com/rojo-rbx/rojo/releases/download/v{version}/Rojo.rbxm")
}

/// Whether `text` looks like a release version (`7.7.1`, `7.5.0-rc.1`); rejects path-like input.
#[must_use]
pub fn valid_version(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_digit())
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
}

/// Version from `rojo --version` output (`Rojo 7.7.1`).
#[must_use]
pub fn parse_cli_version(output: &str) -> Option<String> {
    let token = output.lines().next()?.split_whitespace().last()?;
    valid_version(token).then(|| token.to_owned())
}

/// Version of the `rojo` CLI on `PATH`, if any.
#[must_use]
pub fn cli_version() -> Option<String> {
    let binary = find_in_path("rojo")?;
    let output = Command::new(binary).arg("--version").output().ok()?;
    parse_cli_version(&String::from_utf8_lossy(&output.stdout))
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
}

/// Latest Rojo release version from GitHub.
///
/// # Errors
/// Returns an error on network failure or an unexpected response.
pub fn latest_version(http: &Http) -> Result<String> {
    let body = http.get_text(LATEST_URL)?;
    let release: Release = serde_json::from_str(&body)
        .map_err(|e| Error::Deploy(format!("unexpected response from {LATEST_URL}: {e}")))?;
    let version = release.tag_name.trim_start_matches('v');
    if valid_version(version) {
        Ok(version.to_owned())
    } else {
        Err(Error::Deploy(format!(
            "unexpected response from {LATEST_URL}: tag {:?}",
            release.tag_name
        )))
    }
}

/// Where Studio loads local plugins from (Windows layout; unverified under Wine).
#[must_use]
pub fn plugin_path(runner: &dyn Runner) -> PathBuf {
    deploy::roblox_dir(runner).join("Plugins").join(PLUGIN_FILE)
}

fn version_file(dirs: &Dirs) -> PathBuf {
    dirs.data.join("rojo-plugin-version")
}

/// Version of the plugin radiostrap installed last, if any.
#[must_use]
pub fn installed_version(dirs: &Dirs) -> Option<String> {
    let text = fs::read_to_string(version_file(dirs)).ok()?;
    Some(text.trim().to_owned()).filter(|v| !v.is_empty())
}

/// Download the plugin for `version` (cached) and copy it into Studio's plugin folder.
///
/// # Errors
/// Returns an error for an invalid version, a failed download, a non-model file or I/O failure.
pub fn install(ctx: &Context, runner: &dyn Runner, version: &str) -> Result<PathBuf> {
    if !valid_version(version) {
        return Err(Error::Usage(format!("invalid Rojo version {version:?}")));
    }
    let url = plugin_url(version);
    let cached = ctx
        .dirs
        .downloads()
        .join("rojo")
        .join(version)
        .join("Rojo.rbxm");
    if !cached.is_file() {
        log::info!("downloading Rojo plugin {version}");
        download::fetch_file(&ctx.http, &url, &cached, None)?;
    }
    let mut magic = [0_u8; 8];
    File::open(&cached)
        .and_then(|mut file| file.read_exact(&mut magic))
        .io_context(format!("reading {}", cached.display()))?;
    if &magic != RBXM_MAGIC {
        // Drop the bad file so the next attempt downloads again.
        let _ = fs::remove_file(&cached);
        return Err(Error::Deploy(format!("{url} is not a Roblox model file")));
    }
    let target = plugin_path(runner);
    if let Some(dir) = target.parent() {
        fs::create_dir_all(dir).io_context(format!("creating {}", dir.display()))?;
    }
    fs::copy(&cached, &target).io_context(format!("copying to {}", target.display()))?;
    let record = version_file(&ctx.dirs);
    fs::write(&record, version).io_context(format!("writing {}", record.display()))?;
    log::info!("Rojo plugin {version} installed at {}", target.display());
    Ok(target)
}

/// Match the plugin to the `rojo` CLI on `PATH`; does nothing without the CLI.
///
/// # Errors
/// Returns an error when installing the matching plugin fails.
pub fn refresh(ctx: &Context, runner: &dyn Runner) -> Result<()> {
    let Some(cli) = cli_version() else {
        return Ok(());
    };
    if installed_version(&ctx.dirs).as_deref() == Some(cli.as_str())
        && plugin_path(runner).is_file()
    {
        return Ok(());
    }
    install(ctx, runner, &cli).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(parse_cli_version("Rojo 7.7.1\n"), Some("7.7.1".to_owned()));
        assert_eq!(
            parse_cli_version("rojo 7.5.0-rc.1"),
            Some("7.5.0-rc.1".to_owned())
        );
        assert_eq!(parse_cli_version(""), None);
        assert!(!valid_version("../x"));
        assert!(!valid_version("7.7.1/../../x"));
        assert!(!valid_version(""));
        assert_eq!(
            plugin_url("7.7.1"),
            "https://github.com/rojo-rbx/rojo/releases/download/v7.7.1/Rojo.rbxm"
        );
    }

    #[test]
    fn installed_version_is_trimmed() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(tmp.path());
        assert_eq!(installed_version(&dirs), None);
        fs::create_dir_all(&dirs.data).unwrap();
        fs::write(version_file(&dirs), "7.7.1\n").unwrap();
        assert_eq!(installed_version(&dirs), Some("7.7.1".to_owned()));
    }
}
