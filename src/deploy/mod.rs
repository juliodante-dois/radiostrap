//! Install and update Studio into the prefix's Windows-style `Roblox/Versions` tree.

pub mod download;
pub mod extract;
pub mod layout;
pub mod manifest;
pub mod version;
pub mod webview;

use std::fs::{self, File};
use std::path::{Path, PathBuf};

pub use version::Version;

use crate::context::Context;
use crate::error::{Error, IoContext, Result};
use crate::runner::Runner;
use manifest::Manifest;

/// `%LOCALAPPDATA%\Roblox` on the host filesystem.
#[must_use]
pub fn roblox_dir(runner: &dyn Runner) -> PathBuf {
    runner.local_app_data().join("Roblox")
}

/// Directory holding all installed versions.
#[must_use]
pub fn versions_dir(runner: &dyn Runner) -> PathBuf {
    roblox_dir(runner).join("Versions")
}

/// Read the installed version, if any.
///
/// # Errors
/// Returns an error when the version file exists but is unreadable or invalid.
pub fn installed_version(ctx: &Context) -> Result<Option<Version>> {
    let path = ctx.dirs.current_version_file();
    match fs::read_to_string(&path) {
        Ok(text) => Version::parse(&text).map(Some),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).io_context(format!("reading {}", path.display())),
    }
}

/// Install `version` (skipping extraction if present and `force` is false).
///
/// # Errors
/// Returns an error on network, checksum, extraction or filesystem failure.
pub fn install(ctx: &Context, runner: &dyn Runner, version: &Version, force: bool) -> Result<()> {
    let versions = versions_dir(runner);
    let target = versions.join(version.as_str());
    if target.join("RobloxStudioBeta.exe").is_file() && !force {
        log::info!("{version} already installed");
    } else {
        extract_version(ctx, &versions, &target, version)?;
    }
    write_current_version(ctx, version)?;
    remove_other_versions(&versions, version);
    Ok(())
}

fn extract_version(ctx: &Context, versions: &Path, target: &Path, version: &Version) -> Result<()> {
    let manifest_url = download::package_url(version, "rbxPkgManifest.txt");
    let manifest = Manifest::parse(&ctx.http.get_text(&manifest_url)?)?;
    let staging = versions.join(format!("{version}.tmp"));
    remove_dir_if_exists(&staging)?;
    fs::create_dir_all(&staging).io_context(format!("creating {}", staging.display()))?;
    let cache = ctx.dirs.downloads().join(version.as_str());
    for package in &manifest.packages {
        let Some(directory) = layout::directory_for(&package.name) else {
            log::warn!("skipping unknown package {}", package.name);
            continue;
        };
        let archive = download::fetch_package(&ctx.http, version, package, &cache)?;
        log::info!("extracting {}", package.name);
        let file = File::open(&archive).io_context(format!("opening {}", archive.display()))?;
        extract::extract_zip(file, &staging.join(directory), &package.name)?;
    }
    let settings = staging.join("AppSettings.xml");
    fs::write(&settings, layout::APP_SETTINGS)
        .io_context(format!("writing {}", settings.display()))?;
    remove_dir_if_exists(target)?;
    fs::rename(&staging, target).io_context(format!("renaming {}", staging.display()))?;
    remove_dir_if_exists(&cache)
}

fn write_current_version(ctx: &Context, version: &Version) -> Result<()> {
    let path = ctx.dirs.current_version_file();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).io_context(format!("creating {}", parent.display()))?;
    }
    fs::write(&path, version.as_str()).io_context(format!("writing {}", path.display()))
}

fn remove_dir_if_exists(path: &Path) -> Result<()> {
    match fs::remove_dir_all(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(Error::Io {
            context: format!("removing {}", path.display()),
            source: error,
        }),
        _ => Ok(()),
    }
}

/// Best-effort cleanup of old versions; failures are logged, not fatal.
fn remove_other_versions(versions: &Path, keep: &Version) {
    let Ok(entries) = fs::read_dir(versions) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name() == keep.as_str() {
            continue;
        }
        if let Err(error) = remove_dir_if_exists(&entry.path()) {
            log::warn!("{error}");
        }
    }
}
