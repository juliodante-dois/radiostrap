//! Blocking HTTP client with Radiostrap timeouts.

use std::io::Write;
use std::time::Duration;

use crate::error::{Error, IoContext, Result};

const MICROSOFT_ROOT_PEM: &[u8] = include_bytes!("deploy/microsoft_root.pem");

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
    /// Create a client: 30s to connect, 60s for response headers and for each read.
    ///
    /// No total limit: a large download on a slow link must be able to finish.
    #[must_use]
    pub fn new() -> Self {
        Self::build(None, true)
    }

    /// Client trusting only the Microsoft root CA (needed for the Edge update API).
    #[must_use]
    pub fn microsoft() -> Self {
        Self::build(Some(MICROSOFT_ROOT_PEM), true)
    }

    /// Like [`Http::microsoft`], but plain `http://` URLs are allowed.
    ///
    /// Microsoft's download CDN hands out `http://` links and fails the TLS handshake on
    /// `https://`. Only for files checked against a hash that was obtained over HTTPS.
    #[must_use]
    pub fn microsoft_cdn() -> Self {
        Self::build(Some(MICROSOFT_ROOT_PEM), false)
    }

    fn build(pem: Option<&[u8]>, https_only: bool) -> Self {
        let mut tls = ureq::tls::TlsConfig::builder();
        if let Some(root) = pem.and_then(|pem| ureq::tls::Certificate::from_pem(pem).ok()) {
            tls = tls.root_certs(ureq::tls::RootCerts::new_with_certs(&[root]));
        }
        let config = ureq::Agent::config_builder()
            .https_only(https_only)
            .tls_config(tls.build())
            .timeout_connect(Some(Duration::from_secs(30)))
            .timeout_recv_response(Some(Duration::from_secs(60)))
            .timeout_per_read(Some(Duration::from_secs(60)))
            .build();
        Self {
            agent: config.into(),
        }
    }

    /// POST an empty body (or `body` as JSON when given) and return the response text.
    ///
    /// # Errors
    /// Returns [`Error::Http`] on network or status failure.
    pub fn post_text(&self, url: &str, json_body: Option<&str>) -> Result<String> {
        let request = self.agent.post(url);
        let mut response = match json_body {
            Some(body) => request
                .header("content-type", "application/json")
                .send(body),
            None => request.send_empty(),
        }
        .map_err(|e| Self::fail(url, e))?;
        response
            .body_mut()
            .read_to_string()
            .map_err(|e| Self::fail(url, e))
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

    /// GET `url` into memory, failing when the body is larger than `limit` bytes.
    ///
    /// # Errors
    /// Returns [`Error::Http`] on network or status failure, or an oversized body.
    pub fn get_bytes(&self, url: &str, limit: u64) -> Result<Vec<u8>> {
        let mut response = self.agent.get(url).call().map_err(|e| Self::fail(url, e))?;
        response
            .body_mut()
            .with_config()
            .limit(limit)
            .read_to_vec()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_http_is_refused_before_connecting() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        assert!(Http::new().get_text(&url).is_err());
        assert!(Http::microsoft().get_text(&url).is_err());
        let accepted = listener.accept();
        assert!(
            matches!(&accepted, Err(e) if e.kind() == std::io::ErrorKind::WouldBlock),
            "client connected over plain http"
        );
    }

    #[test]
    fn microsoft_cdn_downloads_over_plain_http() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0_u8; 1024];
            let _ = std::io::Read::read(&mut stream, &mut request).unwrap();
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\ndata")
                .unwrap();
        });
        let mut body = Vec::new();
        Http::microsoft_cdn().download(&url, &mut body).unwrap();
        server.join().unwrap();
        assert_eq!(body, b"data");
    }

    #[test]
    fn embedded_microsoft_root_parses() {
        assert!(ureq::tls::Certificate::from_pem(MICROSOFT_ROOT_PEM).is_ok());
    }
}
