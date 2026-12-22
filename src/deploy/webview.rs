//! Edge `WebView2` runtime installation (Studio's login and Assistant UI need it).
//!
//! Flow mirrors Vinegar: ask Microsoft's update API for the runtime installer of a pinned
//! version, verify its SHA-256, and run it inside the prefix.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::download::fetch_file;
use crate::context::Context;
use crate::error::{Error, IoContext, Result};
use crate::http::Http;
use crate::runner::Runner;

/// Pinned runtime version known to work under Wine (same pin as Vinegar).
pub const DEFAULT_VERSION: &str = "144.0.3719.92";

const API: &str = "https://msedge.api.cdp.microsoft.com/api/v1.1/contents/Browser/namespaces/Default/names/msedge-stable-win-x64/versions";

#[derive(Deserialize)]
struct Download {
    #[serde(rename = "Url")]
    url: String,
    #[serde(rename = "FileId")]
    file_id: String,
    #[serde(rename = "Hashes")]
    hashes: Hashes,
}

#[derive(Deserialize)]
struct Hashes {
    #[serde(rename = "Sha256")]
    sha256: String,
}

/// Where to fetch the runtime installer and what it must hash to.
#[derive(Debug, PartialEq, Eq)]
pub struct Runtime {
    /// Download URL.
    pub url: String,
    /// Expected SHA-256, base64 encoded (Microsoft's format).
    pub sha256_base64: String,
}

/// Pick the full runtime installer (not an Edge delta) for `version` from the API response.
///
/// # Errors
/// Returns [`Error::Deploy`] when the JSON is invalid or has no such runtime.
pub fn pick_runtime(json: &str, version: &str) -> Result<Runtime> {
    let downloads: Vec<Download> = serde_json::from_str(json)
        .map_err(|e| Error::Deploy(format!("unexpected WebView2 download info: {e}")))?;
    let wanted = format!("MicrosoftEdge_X64_{version}.exe");
    downloads
        .into_iter()
        .find(|d| d.file_id == wanted)
        .map(|d| Runtime {
            url: d.url,
            sha256_base64: d.hashes.sha256,
        })
        .ok_or_else(|| {
            Error::Deploy(format!(
                "WebView2 runtime {version} not offered by Microsoft"
            ))
        })
}

/// Standard base64 (with padding).
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = |i: usize| u32::from(chunk.get(i).copied().unwrap_or(0));
        let n = (b(0) << 16) | (b(1) << 8) | b(2);
        for shift_index in 0..4_usize {
            if shift_index > chunk.len() {
                out.push('=');
                continue;
            }
            let index = usize::try_from((n >> (18 - 6 * shift_index)) & 63).unwrap_or(0);
            out.push(char::from(ALPHABET.get(index).copied().unwrap_or(b'A')));
        }
    }
    out
}

fn sha256_base64_of(path: &Path) -> Result<String> {
    let mut file = File::open(path).io_context(format!("opening {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; 64 * 1024].into_boxed_slice();
    loop {
        let read = file
            .read(&mut buffer)
            .io_context(format!("reading {}", path.display()))?;
        let Some(chunk) = buffer.get(..read).filter(|c| !c.is_empty()) else {
            break;
        };
        hasher.update(chunk);
    }
    Ok(base64(&hasher.finalize()))
}

/// Host path where the runtime of `version` ends up inside `prefix`.
#[must_use]
pub fn install_dir(prefix: &Path, version: &str) -> PathBuf {
    prefix
        .join("drive_c/Program Files (x86)/Microsoft/EdgeWebView/Application")
        .join(version)
}

fn download_installer(version: &str, target: &Path) -> Result<()> {
    let info = Http::microsoft().post_text(
        &format!("{API}/{version}/files?action=GenerateDownloadInfo"),
        None,
    )?;
    let runtime = pick_runtime(&info, version)?;
    let unverified = target.with_extension("unverified");
    log::info!("downloading WebView2 runtime {version}");
    // The link is plain http; the SHA-256 below came from the API over HTTPS.
    fetch_file(&Http::microsoft_cdn(), &runtime.url, &unverified, None)?;
    let actual = sha256_base64_of(&unverified)?;
    if actual != runtime.sha256_base64 {
        return Err(Error::Deploy(format!(
            "sha256 mismatch for {}: expected {}, got {actual}",
            runtime.url, runtime.sha256_base64
        )));
    }
    fs::rename(&unverified, target).io_context(format!("renaming {}", unverified.display()))
}

fn run_checked(runner: &dyn Runner, args: &[&str], what: &str) -> Result<std::process::ExitStatus> {
    let args: Vec<_> = args.iter().map(std::ffi::OsString::from).collect();
    runner
        .command(&args)
        .status()
        .io_context(format!("{what} via {}", runner.binary().display()))
}

/// Install the configured `WebView2` runtime into the prefix if it is missing.
///
/// # Errors
/// Returns an error on download, checksum or installer failure.
pub fn ensure_installed(ctx: &Context, runner: &dyn Runner) -> Result<()> {
    let version = ctx.config.studio.webview.as_str();
    if version.is_empty() {
        log::info!("WebView2 installation disabled (studio.webview is empty)");
        return Ok(());
    }
    if !version.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return Err(Error::Deploy(format!(
            "invalid studio.webview version {version:?}"
        )));
    }
    let dir = install_dir(&ctx.dirs.prefix(), version);
    if dir.is_dir() {
        return Ok(());
    }
    let downloads = ctx.dirs.downloads();
    fs::create_dir_all(&downloads).io_context(format!("creating {}", downloads.display()))?;
    let installer = downloads.join(format!("webview-{version}.exe"));
    if !installer.is_file() {
        download_installer(version, &installer)?;
    }
    if runner.kind() == "wine" {
        // Plain Wine needs a win7 override for Edge; Proton already ships one.
        run_checked(
            runner,
            &[
                "reg",
                "add",
                r"HKCU\Software\Wine\AppDefaults\msedgewebview2.exe",
                "/v",
                "Version",
                "/d",
                "win7",
                "/f",
            ],
            "setting msedgewebview2 compatibility",
        )?;
    }
    log::info!("installing WebView2 runtime {version}");
    let installer_arg = installer.to_string_lossy();
    let status = run_checked(
        runner,
        &[
            &installer_arg,
            "--msedgewebview",
            "--do-not-launch-msedge",
            "--system-level",
        ],
        "running WebView2 installer",
    )?;
    if dir.is_dir() {
        Ok(())
    } else {
        Err(Error::Deploy(format!(
            "WebView2 installer ({status}) did not create {}; delete {} and retry",
            dir.display(),
            installer.display()
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_known_vectors() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    #[ignore = "network: downloads the ~185 MB runtime from Microsoft"]
    fn downloads_pinned_runtime() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("webview.exe");
        download_installer(DEFAULT_VERSION, &target).unwrap();
        assert!(target.is_file());
    }

    #[test]
    fn picks_full_runtime_not_delta() {
        let json = r#"[
          {"Url":"u1","FileId":"MicrosoftEdge_X64_1.2.3_1.2.2.exe","Hashes":{"Sha256":"a"}},
          {"Url":"u2","FileId":"MicrosoftEdge_X64_1.2.3.exe","Hashes":{"Sha256":"b"}}]"#;
        let runtime = pick_runtime(json, "1.2.3").unwrap();
        assert_eq!(
            runtime,
            Runtime {
                url: "u2".into(),
                sha256_base64: "b".into()
            }
        );
        assert!(pick_runtime(json, "9.9").is_err());
        assert!(pick_runtime("nope", "1.2.3").is_err());
    }
}
