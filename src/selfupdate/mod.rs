//! Update Radiostrap itself from its GitHub releases.
//!
//! Trust comes from an Ed25519 signature checked against a key built into this binary, not from
//! GitHub or TLS: a replaced release asset is rejected. Nothing is installed without the user
//! asking for it.

pub mod manifest;
mod replace;

use crate::error::Result;
use crate::http::Http;
use crate::paths;
use manifest::{ReleaseVersion, Update};

/// Ed25519 public key (DER) matching the `UPDATE_SIGNING_KEY` release secret.
pub const PUBLIC_KEY: &[u8] = include_bytes!("public_key.der");

const RELEASES: &str = "https://github.com/juliodante-dois/radiostrap/releases";
const MANIFEST_NAME: &str = "update-manifest.signed";
const MAX_MANIFEST_BYTES: u64 = 64 * 1024;

/// Look for a newer release of this build.
///
/// # Errors
/// Returns an error on network failure or when the manifest is not validly signed.
pub fn available(http: &Http) -> Result<Option<Update>> {
    let url = format!("{RELEASES}/latest/download/{MANIFEST_NAME}");
    let signed = http.get_bytes(&url, MAX_MANIFEST_BYTES)?;
    manifest::pick(
        manifest::open(&signed, PUBLIC_KEY)?,
        ReleaseVersion::parse(env!("CARGO_PKG_VERSION"))?,
        std::env::consts::ARCH,
        cfg!(feature = "gui"),
    )
}

/// Download `update`, verify it and replace the running executable's file.
///
/// # Errors
/// Returns an error, leaving the current executable untouched, when any step fails.
pub fn install(http: &Http, update: &Update) -> Result<()> {
    let executable = paths::executable()?;
    replace::check_owner(&executable)?;
    let url = format!(
        "{RELEASES}/download/v{}/{}",
        update.version, update.file_name
    );
    log::info!("downloading {url}");
    // Kept in memory so the bytes that were verified are the bytes that get installed.
    let binary = http.get_bytes(&url, update.size)?;
    update.verify(&binary)?;
    replace::replace(&executable, &binary, update.version)
}

/// Log a notice from a background thread when a newer release exists.
pub fn notify_in_background() {
    std::thread::spawn(|| match available(&Http::new()) {
        Ok(Some(update)) => log::info!(
            "Radiostrap {} is available; run `radiostrap self-update`",
            update.version
        ),
        Ok(None) => {}
        Err(error) => log::debug!("Radiostrap update check skipped: {error}"),
    });
}
