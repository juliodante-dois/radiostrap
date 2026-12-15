//! Display backend: how Wine reaches the desktop (`XWayland`, native Wayland driver, or Xorg).

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// Which Wine graphics driver talks to the desktop.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DisplayBackend {
    /// X11 driver through `XWayland` (or any X server); the default.
    #[default]
    Xwayland,
    /// Wine's native Wayland driver (`winewayland.drv`).
    Wayland,
    /// X11 driver on a pure Xorg session: Wayland is hidden from the process.
    X11,
}

impl fmt::Display for DisplayBackend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Xwayland => "xwayland",
            Self::Wayland => "wayland",
            Self::X11 => "x11",
        })
    }
}

impl DisplayBackend {
    /// Variables to set. Proton needs its own switch; plain Wine picks a driver from the
    /// sockets it can reach.
    #[must_use]
    pub fn env(self, proton: bool) -> Vec<(String, String)> {
        match (self, proton) {
            (Self::Wayland, true) => vec![("PROTON_ENABLE_WAYLAND".to_owned(), "1".to_owned())],
            (Self::Xwayland | Self::X11, true) => {
                vec![("PROTON_ENABLE_WAYLAND".to_owned(), "0".to_owned())]
            }
            (_, false) => Vec::new(),
        }
    }

    /// Variables to remove so Wine cannot pick the other driver.
    #[must_use]
    pub fn unset(self) -> &'static [&'static str] {
        match self {
            Self::Xwayland => &[],
            Self::Wayland => &["DISPLAY"],
            Self::X11 => &["WAYLAND_DISPLAY"],
        }
    }

    /// Check the session offers what this backend needs.
    ///
    /// # Errors
    /// Returns [`Error::Runner`] naming the missing variable and the config key to change.
    pub fn preflight(self, has_display: bool, has_wayland_display: bool) -> Result<()> {
        let (ok, missing, hint) = match self {
            Self::Xwayland | Self::X11 => (has_display, "DISPLAY", "no X server is reachable"),
            Self::Wayland => (
                has_wayland_display,
                "WAYLAND_DISPLAY",
                "no Wayland compositor is reachable",
            ),
        };
        if ok {
            Ok(())
        } else {
            Err(Error::Runner(format!(
                "studio.display = \"{self}\" but ${missing} is not set ({hint}); \
                 start from a graphical session or change studio.display"
            )))
        }
    }

    /// [`Self::preflight`] against the process environment.
    ///
    /// # Errors
    /// See [`Self::preflight`].
    pub fn preflight_env(self) -> Result<()> {
        let set = |name| std::env::var_os(name).is_some_and(|v| !v.is_empty());
        self.preflight(set("DISPLAY"), set("WAYLAND_DISPLAY"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_and_unset_per_backend() {
        assert_eq!(DisplayBackend::Wayland.unset(), ["DISPLAY"]);
        assert_eq!(DisplayBackend::X11.unset(), ["WAYLAND_DISPLAY"]);
        assert_eq!(DisplayBackend::Xwayland.unset().len(), 0);
        assert_eq!(
            DisplayBackend::Wayland.env(true),
            [("PROTON_ENABLE_WAYLAND".into(), "1".into())]
        );
        assert_eq!(DisplayBackend::Wayland.env(false).len(), 0);
        assert_eq!(
            DisplayBackend::X11.env(true),
            [("PROTON_ENABLE_WAYLAND".into(), "0".into())]
        );
    }

    #[test]
    fn preflight_names_the_missing_socket() {
        assert!(DisplayBackend::Xwayland.preflight(true, false).is_ok());
        assert!(DisplayBackend::Wayland.preflight(true, true).is_ok());
        let err = DisplayBackend::Wayland
            .preflight(true, false)
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("WAYLAND_DISPLAY") && err.contains("studio.display"),
            "{err}"
        );
        assert!(DisplayBackend::X11.preflight(false, true).is_err());
    }
}
