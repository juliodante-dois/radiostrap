//! Studio version lookup.

use std::fmt;

use serde::Deserialize;

use crate::error::{Error, Result};
use crate::http::Http;

const VERSION_URL: &str = "https://clientsettingscdn.roblox.com/v2/client-version/WindowsStudio64";

/// A Roblox deployment id such as `version-1c723b482cbb4ba4`.
///
/// Validated on construction because it becomes a directory name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version(String);

impl Version {
    /// Validate and wrap a version string.
    ///
    /// # Errors
    /// Returns [`Error::Deploy`] when the string is not `version-<alphanumerics>`.
    pub fn parse(text: &str) -> Result<Self> {
        let text = text.trim();
        let valid = text.strip_prefix("version-").is_some_and(|rest| {
            !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric())
        });
        if valid {
            Ok(Self(text.to_owned()))
        } else {
            Err(Error::Deploy(format!(
                "invalid Studio version string {text:?}"
            )))
        }
    }

    /// The version as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Deserialize)]
struct VersionResponse {
    #[serde(rename = "clientVersionUpload")]
    client_version_upload: String,
}

/// Query the latest Studio version.
///
/// # Errors
/// Returns an error on network failure or an unexpected response.
pub fn latest(http: &Http) -> Result<Version> {
    let body = http.get_text(VERSION_URL)?;
    let response: VersionResponse = serde_json::from_str(&body)
        .map_err(|e| Error::Deploy(format!("unexpected response from {VERSION_URL}: {e}")))?;
    Version::parse(&response.client_version_upload)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_path_like_versions() {
        assert!(Version::parse("version-abc123").is_ok());
        assert!(Version::parse("version-../x").is_err());
        assert!(Version::parse("abc").is_err());
        assert!(Version::parse("version-").is_err());
    }
}
