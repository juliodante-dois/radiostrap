//! Signed update manifest: signature check, version comparison and file selection. No I/O.
//!
//! Format: a 64-byte Ed25519 signature followed by the JSON it signs. One file, so signature
//! and payload can never come from different releases.

use std::fmt;

use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::deploy::download::hex;
use crate::error::{Error, Result};

const SIGNATURE_BYTES: usize = 64;

/// Largest binary accepted, even when signed.
const MAX_BINARY_BYTES: u64 = 256 * 1024 * 1024;

/// A `major.minor.patch` release version.
///
/// Strictly numeric because it becomes part of a URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ReleaseVersion {
    major: u32,
    minor: u32,
    patch: u32,
}

impl ReleaseVersion {
    /// Parse `major.minor.patch`.
    ///
    /// # Errors
    /// Returns [`Error::Deploy`] for anything else, including pre-release suffixes.
    pub fn parse(text: &str) -> Result<Self> {
        let number = |part: Option<&str>| {
            part.filter(|p| p.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|p| p.parse::<u32>().ok())
        };
        let mut parts = text.split('.');
        match (
            number(parts.next()),
            number(parts.next()),
            number(parts.next()),
            parts.next(),
        ) {
            (Some(major), Some(minor), Some(patch), None) => Ok(Self {
                major,
                minor,
                patch,
            }),
            _ => Err(Error::Deploy(format!(
                "invalid Radiostrap version {text:?}"
            ))),
        }
    }
}

impl fmt::Display for ReleaseVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Signed description of one release.
#[derive(Debug, Deserialize)]
pub struct Manifest {
    version: String,
    files: Vec<ManifestFile>,
}

#[derive(Debug, Deserialize)]
struct ManifestFile {
    name: String,
    size: u64,
    sha256: String,
}

/// A newer release for this machine, taken from a verified manifest.
#[derive(Debug, PartialEq, Eq)]
pub struct Update {
    /// Version offered.
    pub version: ReleaseVersion,
    /// Release asset holding the binary.
    pub file_name: String,
    /// Exact size in bytes.
    pub size: u64,
    /// Lowercase hex SHA-256.
    sha256: String,
}

/// Verify the signature of `signed` with `public_key`, then parse the manifest.
///
/// # Errors
/// Returns [`Error::Deploy`] when the signature is wrong or the JSON is invalid.
pub fn open(signed: &[u8], public_key: &[u8]) -> Result<Manifest> {
    let (signature, payload) = signed
        .split_at_checked(SIGNATURE_BYTES)
        .ok_or_else(|| Error::Deploy("update manifest is truncated; try again later".to_owned()))?;
    UnparsedPublicKey::new(&ED25519, public_key)
        .verify(payload, signature)
        .map_err(|_| {
            Error::Deploy("update manifest has an invalid signature; not updating".to_owned())
        })?;
    serde_json::from_slice(payload)
        .map_err(|e| Error::Deploy(format!("unexpected update manifest: {e}")))
}

/// Release asset name of the bare binary for `arch` (`x86_64`, `aarch64`).
#[must_use]
pub fn binary_name(version: ReleaseVersion, arch: &str, gui: bool) -> String {
    let suffix = if gui { "" } else { "-cli" };
    format!("radiostrap-{version}-{arch}-linux{suffix}.bin")
}

/// The update for this build, or `None` unless the manifest is strictly newer than `current`.
///
/// An older signed manifest must never downgrade an install, so equal and lower are ignored.
///
/// # Errors
/// Returns [`Error::Deploy`] when the manifest has no usable binary for `arch`.
pub fn pick(
    manifest: Manifest,
    current: ReleaseVersion,
    arch: &str,
    gui: bool,
) -> Result<Option<Update>> {
    let version = ReleaseVersion::parse(&manifest.version)?;
    if version <= current {
        return Ok(None);
    }
    let wanted = binary_name(version, arch, gui);
    let file = manifest
        .files
        .into_iter()
        .find(|file| file.name == wanted)
        .ok_or_else(|| Error::Deploy(format!("Radiostrap {version} has no {wanted}")))?;
    if file.size > MAX_BINARY_BYTES {
        return Err(Error::Deploy(format!(
            "{wanted} is too large ({} bytes)",
            file.size
        )));
    }
    Ok(Some(Update {
        version,
        file_name: file.name,
        size: file.size,
        sha256: file.sha256,
    }))
}

impl Update {
    /// Check downloaded bytes against the signed size and SHA-256.
    ///
    /// # Errors
    /// Returns [`Error::Deploy`] on any difference.
    pub fn verify(&self, binary: &[u8]) -> Result<()> {
        let actual = hex(&Sha256::digest(binary));
        if u64::try_from(binary.len()) == Ok(self.size) && actual == self.sha256 {
            return Ok(());
        }
        Err(Error::Deploy(format!(
            "{} does not match the signed manifest (sha256 {actual}, expected {}); not updating",
            self.file_name, self.sha256
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};

    fn version(text: &str) -> ReleaseVersion {
        ReleaseVersion::parse(text).unwrap()
    }

    fn payload(release: &str) -> Vec<u8> {
        format!(
            r#"{{"version":"{release}","files":[{{"name":"radiostrap-{release}-x86_64-linux.bin","size":3,"sha256":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"}}]}}"#
        )
        .into_bytes()
    }

    fn sign(key: &Ed25519KeyPair, payload: &[u8]) -> Vec<u8> {
        [key.sign(payload).as_ref(), payload].concat()
    }

    #[test]
    fn accepts_only_the_right_key_and_untouched_payload() {
        let key = Ed25519KeyPair::generate().unwrap();
        let other = Ed25519KeyPair::generate().unwrap();
        let signed = sign(&key, &payload("1.2.3"));
        assert!(open(&signed, key.public_key().as_ref()).is_ok());
        assert!(open(&signed, other.public_key().as_ref()).is_err());
        assert!(open(&signed, super::super::PUBLIC_KEY).is_err());
        let mut tampered = signed.clone();
        *tampered.last_mut().unwrap() ^= 1;
        assert!(open(&tampered, key.public_key().as_ref()).is_err());
        assert!(open(&signed[..40], key.public_key().as_ref()).is_err());
        assert!(open(&[], key.public_key().as_ref()).is_err());
    }

    #[test]
    fn never_offers_same_or_older_versions() {
        let offer = |current: &str| {
            let manifest = serde_json::from_slice(&payload("0.10.0")).unwrap();
            pick(manifest, version(current), "x86_64", true).unwrap()
        };
        assert_eq!(offer("0.9.9").unwrap().version, version("0.10.0"));
        assert!(offer("0.10.0").is_none());
        assert!(offer("0.10.1").is_none());
        assert!(offer("1.0.0").is_none());
    }

    #[test]
    fn missing_build_is_an_error() {
        let manifest = || serde_json::from_slice(&payload("2.0.0")).unwrap();
        assert!(pick(manifest(), version("1.0.0"), "aarch64", true).is_err());
        assert!(pick(manifest(), version("1.0.0"), "x86_64", false).is_err());
    }

    #[test]
    fn binary_must_match_size_and_hash() {
        let manifest = serde_json::from_slice(&payload("2.0.0")).unwrap();
        let update = pick(manifest, version("1.0.0"), "x86_64", true)
            .unwrap()
            .unwrap();
        assert!(update.verify(b"abc").is_ok());
        assert!(update.verify(b"abd").is_err());
        assert!(update.verify(b"abcd").is_err());
    }

    #[test]
    fn rejects_malformed_versions() {
        for text in [
            "1.2",
            "1.2.3.4",
            "1.2.3-rc1",
            "1.2.+3",
            "../1.2.3",
            "1..3",
            "",
        ] {
            assert!(ReleaseVersion::parse(text).is_err(), "{text}");
        }
    }
}
