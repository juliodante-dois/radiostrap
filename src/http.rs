//! Blocking HTTP client with Radiostrap timeouts.

use std::io::Write;
use std::time::Duration;

use crate::error::{Error, IoContext, Result};

/// Thin wrapper over a `ureq` agent.
pub struct Http {
    agent: ureq::Agent,
}

impl Default for Http {
    fn default() -> Self {
        Self::new()
    }
}

impl Http {
    /// Create a client: 30s connect timeout, 300s per request.
    #[must_use]
    pub fn new() -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(30)))
            .timeout_global(Some(Duration::from_secs(300)))
            .build();
        Self {
            agent: config.into(),
        }
    }

    fn fail(url: &str, error: impl std::fmt::Display) -> Error {
        Error::Http {
            url: url.to_owned(),
            message: error.to_string(),
        }
    }

    /// GET `url` as text.
    ///
    /// # Errors
    /// Returns [`Error::Http`] on network or status failure.
    pub fn get_text(&self, url: &str) -> Result<String> {
        let mut response = self.agent.get(url).call().map_err(|e| Self::fail(url, e))?;
        response
            .body_mut()
            .read_to_string()
            .map_err(|e| Self::fail(url, e))
    }

    /// GET `url`, streaming the body into `out`. Returns bytes written.
    ///
    /// # Errors
    /// Returns an error on network failure or when writing fails.
    pub fn download(&self, url: &str, out: &mut impl Write) -> Result<u64> {
        let response = self.agent.get(url).call().map_err(|e| Self::fail(url, e))?;
        let mut reader = response.into_body().into_reader();
        std::io::copy(&mut reader, out).io_context(format!("downloading {url}"))
    }
}
