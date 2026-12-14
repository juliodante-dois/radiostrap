//! Package download with MD5 verification and a resumable cache.

use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use md5::{Digest, Md5};

use super::manifest::Package;
use super::version::Version;
use crate::error::{Error, IoContext, Result};
use crate::http::Http;

const CDN: &str = "https://setup.rbxcdn.com";

/// URL of a file belonging to `version`.
#[must_use]
pub fn package_url(version: &Version, file: &str) -> String {
    format!("{CDN}/{version}-{file}")
}

/// Lowercase hex MD5 of a file.
///
/// # Errors
/// Returns an error when the file cannot be read.
pub fn md5_of(path: &Path) -> Result<String> {
    let mut file = File::open(path).io_context(format!("opening {}", path.display()))?;
    let mut hasher = Md5::new();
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
    Ok(hasher
        .finalize()
        .iter()
        .fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        }))
}

fn fetch_once(http: &Http, url: &str, part: &Path) -> Result<()> {
    let file = File::create(part).io_context(format!("creating {}", part.display()))?;
    let mut writer = BufWriter::new(file);
    http.download(url, &mut writer)?;
    writer
        .flush()
        .io_context(format!("writing {}", part.display()))
}

/// Download `package` into `dir` (reusing a verified file) and return its path.
///
/// # Errors
/// Returns an error on network failure (after one retry), I/O failure or MD5 mismatch.
pub fn fetch_package(
    http: &Http,
    version: &Version,
    package: &Package,
    dir: &Path,
) -> Result<PathBuf> {
    fs::create_dir_all(dir).io_context(format!("creating {}", dir.display()))?;
    let final_path = dir.join(&package.name);
    if final_path.is_file() && md5_of(&final_path)? == package.md5 {
        log::debug!("reusing cached {}", final_path.display());
        return Ok(final_path);
    }
    let url = package_url(version, &package.name);
    let part = dir.join(format!("{}.part", package.name));
    log::info!(
        "downloading {} ({} bytes)",
        package.name,
        package.packed_size
    );
    if let Err(first) = fetch_once(http, &url, &part) {
        log::warn!("{first}; retrying once");
        thread::sleep(Duration::from_secs(1));
        fetch_once(http, &url, &part)?;
    }
    let actual = md5_of(&part)?;
    if actual != package.md5 {
        return Err(Error::Deploy(format!(
            "md5 mismatch for {url}: expected {}, got {actual}",
            package.md5
        )));
    }
    fs::rename(&part, &final_path).io_context(format!("renaming {}", part.display()))?;
    Ok(final_path)
}
