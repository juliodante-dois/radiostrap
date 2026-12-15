//! User configuration (`config.toml`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::display::DisplayBackend;
use crate::error::{Error, IoContext, Result};
use crate::fflags::FlagValue;
use crate::render::Renderer;

/// Which compatibility runner to use.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunnerKind {
    /// Prefer `umu-run`, fall back to `wine`.
    #[default]
    Auto,
    /// Plain Wine.
    Wine,
    /// umu-launcher (Proton).
    Umu,
}

/// `[runner]` section.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunnerConfig {
    /// Runner selection.
    pub kind: RunnerKind,
    /// Explicit `wine` binary.
    pub wine_bin: Option<PathBuf>,
    /// Explicit `umu-run` binary.
    pub umu_bin: Option<PathBuf>,
    /// Proton build for umu (default `GE-Proton`).
    pub proton_path: Option<PathBuf>,
}

/// Wine colour theme selection.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeSetting {
    /// Follow the desktop's light/dark preference.
    #[default]
    Auto,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

/// `[studio]` section.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct StudioConfig {
    /// Extra arguments passed to Studio before user arguments.
    pub extra_args: Vec<String>,
    /// Edge `WebView2` runtime version to install; empty disables `WebView2` installation.
    pub webview: String,
    /// Theme applied to the prefix before launching Studio.
    pub theme: ThemeSetting,
    /// Graphics backend: `vulkan` (default), `dxvk` or `opengl`.
    pub renderer: Renderer,
    /// How Wine reaches the desktop: `xwayland` (default), `wayland` or `x11`.
    pub display: DisplayBackend,
    /// Run Studio inside a Wine virtual desktop of this size (`"1920x1080"`); empty disables.
    pub virtual_desktop: String,
    /// Extra `FFlags` written to `ClientAppSettings.json` (`[studio.fflags]`).
    pub fflags: BTreeMap<String, FlagValue>,
}

impl Default for StudioConfig {
    fn default() -> Self {
        Self {
            extra_args: Vec::new(),
            webview: crate::deploy::webview::DEFAULT_VERSION.to_owned(),
            theme: ThemeSetting::Auto,
            renderer: Renderer::default(),
            display: DisplayBackend::default(),
            virtual_desktop: String::new(),
            fflags: BTreeMap::new(),
        }
    }
}

/// Whole configuration file.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Config {
    /// Runner settings.
    pub runner: RunnerConfig,
    /// Studio settings.
    pub studio: StudioConfig,
    /// Extra environment variables for every runner invocation.
    pub env: BTreeMap<String, String>,
}

impl Config {
    /// Parse config text; `path` is used in error messages.
    ///
    /// # Errors
    /// Returns [`Error::Config`] on invalid TOML or unknown keys.
    pub fn parse(text: &str, path: &Path) -> Result<Self> {
        toml::from_str(text).map_err(|error| Error::Config {
            path: path.to_path_buf(),
            message: error.to_string(),
        })
    }

    /// Load the config file; a missing file yields defaults.
    ///
    /// # Errors
    /// Returns an error when the file is unreadable or invalid.
    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::parse(&text, path),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error).io_context(format!("reading {}", path.display())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_key_is_config_error() {
        let err = Config::parse("[runner]\nbogus = 1\n", Path::new("c.toml")).unwrap_err();
        assert!(matches!(err, Error::Config { .. }));
    }

    #[test]
    fn parses_values() {
        let cfg = Config::parse(
            "[runner]\nkind = \"umu\"\n[studio]\nextra_args = [\"-x\"]\n[env]\nA = \"b\"\n",
            Path::new("c.toml"),
        )
        .unwrap();
        assert_eq!(cfg.runner.kind, RunnerKind::Umu);
        assert_eq!(cfg.studio.extra_args, ["-x"]);
        assert_eq!(cfg.env.get("A").map(String::as_str), Some("b"));
    }

    #[test]
    fn parses_renderer_and_fflags() {
        let cfg = Config::parse(
            "[studio]\nrenderer = \"opengl\"\n[studio.fflags]\nFFlagA = true\nDFIntB = 7\nFStringC = \"x\"\n",
            Path::new("c.toml"),
        )
        .unwrap();
        assert_eq!(cfg.studio.renderer, Renderer::OpenGl);
        assert_eq!(cfg.studio.display, DisplayBackend::Xwayland);
        assert_eq!(
            cfg.studio.fflags.get("FFlagA"),
            Some(&FlagValue::Bool(true))
        );
        assert_eq!(cfg.studio.fflags.get("DFIntB"), Some(&FlagValue::Int(7)));
        assert_eq!(
            cfg.studio.fflags.get("FStringC"),
            Some(&FlagValue::Text("x".into()))
        );
        assert!(Config::parse("[studio]\nrenderer = \"d3d9\"\n", Path::new("c.toml")).is_err());
        assert_eq!(Config::default().studio.renderer, Renderer::Vulkan);
    }

    #[test]
    fn missing_file_is_default() {
        let cfg = Config::load(Path::new("/nonexistent/radiostrap.toml")).unwrap();
        assert_eq!(cfg.runner.kind, RunnerKind::Auto);
        assert_eq!(cfg.studio.webview, crate::deploy::webview::DEFAULT_VERSION);
    }
}
