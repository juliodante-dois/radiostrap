//! Renderer backends: which Roblox graphics `FFlags` and Wine/`WebView2` environment each one needs.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// Graphics backend used by Studio.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Renderer {
    /// Roblox's native Vulkan renderer.
    #[default]
    Vulkan,
    /// Direct3D 11 translated to Vulkan by DXVK.
    ///
    /// Proton (`umu`) bundles DXVK; plain Wine needs DXVK installed in the prefix by the user.
    Dxvk,
    /// OpenGL.
    #[serde(rename = "opengl")]
    OpenGl,
}

impl fmt::Display for Renderer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Vulkan => "vulkan",
            Self::Dxvk => "dxvk",
            Self::OpenGl => "opengl",
        })
    }
}

/// Roblox's renderer names as used in `FFlagDebugGraphicsPrefer*` / `Disable*`.
const ROBLOX_BACKENDS: [&str; 4] = ["D3D11", "Vulkan", "D3D11FL10", "OpenGL"];

impl Renderer {
    /// Roblox backend name this renderer selects.
    #[must_use]
    pub fn roblox_backend(self) -> &'static str {
        match self {
            Self::Vulkan => "Vulkan",
            Self::Dxvk => "D3D11",
            Self::OpenGl => "OpenGL",
        }
    }

    /// `FFlags` that force this backend and disable every other one.
    #[must_use]
    pub fn fflags(self) -> BTreeMap<String, bool> {
        let chosen = self.roblox_backend();
        ROBLOX_BACKENDS
            .iter()
            .flat_map(|backend| {
                let selected = *backend == chosen;
                [
                    (format!("FFlagDebugGraphicsPrefer{backend}"), selected),
                    (format!("FFlagDebugGraphicsDisable{backend}"), !selected),
                ]
            })
            .collect()
    }

    /// Environment this renderer needs; user `[env]` entries override it.
    ///
    /// `cache_dir` holds the DXVK state cache.
    #[must_use]
    pub fn env(self, cache_dir: &Path) -> BTreeMap<String, String> {
        let angle = match self {
            Self::OpenGl => "gl",
            Self::Vulkan | Self::Dxvk => "vulkan",
        };
        let wined3d = match self {
            Self::OpenGl => "renderer=gl",
            Self::Vulkan | Self::Dxvk => "renderer=vulkan",
        };
        let mut env = BTreeMap::from([
            (
                "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS".to_owned(),
                format!("--in-process-gpu --use-angle={angle}"),
            ),
            ("WINE_D3D_CONFIG".to_owned(), wined3d.to_owned()),
        ]);
        if self == Self::Dxvk {
            env.insert("DXVK_LOG_LEVEL".to_owned(), "warn".to_owned());
            env.insert(
                "DXVK_STATE_CACHE_PATH".to_owned(),
                cache_dir.to_string_lossy().into_owned(),
            );
        }
        env
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vulkan_flags_prefer_vulkan_only() {
        let flags = Renderer::Vulkan.fflags();
        assert_eq!(flags.len(), 8);
        assert_eq!(flags.get("FFlagDebugGraphicsPreferVulkan"), Some(&true));
        assert_eq!(flags.get("FFlagDebugGraphicsDisableVulkan"), Some(&false));
        assert_eq!(flags.get("FFlagDebugGraphicsPreferD3D11"), Some(&false));
        assert_eq!(flags.get("FFlagDebugGraphicsDisableOpenGL"), Some(&true));
    }

    #[test]
    fn dxvk_selects_d3d11_and_opengl_uses_gl_angle() {
        assert_eq!(
            Renderer::Dxvk.fflags().get("FFlagDebugGraphicsPreferD3D11"),
            Some(&true)
        );
        let gl = Renderer::OpenGl.env(Path::new("/c"));
        assert_eq!(
            gl.get("WINE_D3D_CONFIG").map(String::as_str),
            Some("renderer=gl")
        );
        assert!(gl["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"].ends_with("=gl"));
        let dxvk = Renderer::Dxvk.env(Path::new("/c"));
        assert_eq!(
            dxvk.get("DXVK_STATE_CACHE_PATH").map(String::as_str),
            Some("/c")
        );
        assert!(
            !Renderer::Vulkan
                .env(Path::new("/c"))
                .contains_key("DXVK_STATE_CACHE_PATH")
        );
    }
}
