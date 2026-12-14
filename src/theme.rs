//! Make Wine's colours follow the desktop's light/dark preference.

use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs;
use std::process::Command;

use crate::config::ThemeSetting;
use crate::context::Context;
use crate::error::{Error, IoContext, Result};
use crate::runner::Runner;

/// `(name, "r g b")` Windows colour entries (palette matches Vinegar's GNOME-style themes).
type Palette = &'static [(&'static str, &'static str)];

const DARK: Palette = &[
    ("ActiveBorder", "34 34 38"),
    ("ActiveTitle", "46 46 50"),
    ("AppWorkSpace", "45 45 49"),
    ("Background", "29 29 32"),
    ("ButtonAlternativeFace", "98 160 234"),
    ("ButtonDkShadow", "22 22 25"),
    ("ButtonFace", "46 46 50"),
    ("ButtonHilight", "57 57 61"),
    ("ButtonLight", "53 53 57"),
    ("ButtonShadow", "25 25 28"),
    ("ButtonText", "255 255 255"),
    ("GradientActiveTitle", "46 46 50"),
    ("GradientInactiveTitle", "40 40 44"),
    ("GrayText", "136 136 136"),
    ("Hilight", "98 160 234"),
    ("HilightText", "255 255 255"),
    ("InactiveBorder", "40 40 44"),
    ("InactiveTitle", "40 40 44"),
    ("InactiveTitleText", "211 211 211"),
    ("InfoText", "255 255 255"),
    ("InfoWindow", "54 54 58"),
    ("Menu", "54 54 58"),
    ("MenuBar", "46 46 50"),
    ("MenuHilight", "98 160 234"),
    ("MenuText", "255 255 255"),
    ("Scrollbar", "46 46 50"),
    ("TitleText", "255 255 255"),
    ("Window", "29 29 32"),
    ("WindowFrame", "46 46 50"),
    ("WindowText", "255 255 255"),
];

const LIGHT: Palette = &[
    ("ActiveBorder", "255 255 255"),
    ("ActiveTitle", "50 150 250"),
    ("AppWorkSpace", "128 128 128"),
    ("Background", "37 111 149"),
    ("ButtonAlternateFace", "255 255 255"),
    ("ButtonAlternativeFace", "98 160 234"),
    ("ButtonDkShadow", "106 106 106"),
    ("ButtonFace", "245 245 245"),
    ("ButtonHilight", "255 255 255"),
    ("ButtonLight", "227 227 227"),
    ("ButtonShadow", "166 166 166"),
    ("ButtonText", "0 0 0"),
    ("GradientActiveTitle", "50 150 250"),
    ("GradientInactiveTitle", "128 128 128"),
    ("GrayText", "106 106 106"),
    ("Hilight", "48 150 250"),
    ("HilightText", "255 255 255"),
    ("HotTrackingColor", "48 150 250"),
    ("InactiveBorder", "255 255 255"),
    ("InactiveTitle", "128 128 128"),
    ("InactiveTitleText", "200 200 200"),
    ("InfoText", "0 0 0"),
    ("InfoWindow", "255 255 255"),
    ("Menu", "255 255 255"),
    ("MenuBar", "255 255 255"),
    ("MenuHilight", "48 150 250"),
    ("MenuText", "0 0 0"),
    ("Scrollbar", "255 255 255"),
    ("TitleText", "0 0 0"),
    ("Window", "255 255 255"),
    ("WindowFrame", "158 158 158"),
    ("WindowText", "0 0 0"),
];

/// Render the `.reg` file that switches the prefix to the dark or light theme.
#[must_use]
pub fn render_reg(dark: bool) -> String {
    let mut out = String::from("Windows Registry Editor Version 5.00\r\n\r\n");
    out.push_str(
        "[HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\ThemeManager]\r\n\
         \"ColorName\"=-\r\n\"DllName\"=-\r\n\"SizeName\"=-\r\n\
         \"LoadedBefore\"=\"0\"\r\n\"ThemeActive\"=\"0\"\r\n\r\n",
    );
    let light_flag = u32::from(!dark);
    let _ = write!(
        out,
        "[HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize]\r\n\
         \"AppsUseLightTheme\"=dword:{light_flag:08x}\r\n\
         \"SystemUsesLightTheme\"=dword:{light_flag:08x}\r\n\r\n"
    );
    out.push_str("[HKEY_CURRENT_USER\\Control Panel\\Colors]\r\n");
    for (name, rgb) in if dark { DARK } else { LIGHT } {
        let _ = write!(out, "\"{name}\"=\"{rgb}\"\r\n");
    }
    out
}

fn output_of(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Interpret the portal's `color-scheme` reply (`(<<uint32 1>>,)`): 1 = dark.
#[must_use]
pub fn parse_portal_scheme(reply: &str) -> Option<bool> {
    let (_, tail) = reply.split_once("uint32 ")?;
    match tail.trim_start().chars().next()? {
        '1' => Some(true),
        '0' | '2' => Some(false),
        _ => None,
    }
}

/// Ask the desktop: XDG portal first, then GNOME gsettings. `None` when unknown.
#[must_use]
pub fn system_prefers_dark() -> Option<bool> {
    let portal = output_of(
        "gdbus",
        &[
            "call",
            "--session",
            "--dest",
            "org.freedesktop.portal.Desktop",
            "--object-path",
            "/org/freedesktop/portal/desktop",
            "--method",
            "org.freedesktop.portal.Settings.Read",
            "org.freedesktop.appearance",
            "color-scheme",
        ],
    );
    if let Some(dark) = portal.as_deref().and_then(parse_portal_scheme) {
        return Some(dark);
    }
    let scheme = output_of(
        "gsettings",
        &["get", "org.gnome.desktop.interface", "color-scheme"],
    )?;
    Some(scheme.contains("prefer-dark"))
}

/// Apply the configured theme to the prefix. Does nothing when the preference is unknown.
///
/// # Errors
/// Returns an error when the `.reg` file cannot be written or imported.
pub fn apply(ctx: &Context, runner: &dyn Runner) -> Result<()> {
    let preferred = match ctx.config.studio.theme {
        ThemeSetting::Dark => Some(true),
        ThemeSetting::Light => Some(false),
        ThemeSetting::Auto => system_prefers_dark(),
    };
    let Some(dark) = preferred else {
        log::debug!("system theme unknown; leaving Wine theme unchanged");
        return Ok(());
    };
    let path = ctx.dirs.data.join("theme.reg");
    fs::create_dir_all(&ctx.dirs.data)
        .io_context(format!("creating {}", ctx.dirs.data.display()))?;
    fs::write(&path, render_reg(dark)).io_context(format!("writing {}", path.display()))?;
    log::debug!("applying {} theme", if dark { "dark" } else { "light" });
    let args = [
        OsString::from("regedit"),
        OsString::from("/S"),
        path.into_os_string(),
    ];
    let status = runner
        .command(&args)
        .status()
        .io_context(format!("importing theme via {}", runner.binary().display()))?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::Runner(format!(
            "regedit theme import failed: {status}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reg_dark_vs_light() {
        let dark = render_reg(true);
        assert!(dark.contains("\"AppsUseLightTheme\"=dword:00000000"));
        assert!(dark.contains("\"Window\"=\"29 29 32\""));
        let light = render_reg(false);
        assert!(light.contains("\"AppsUseLightTheme\"=dword:00000001"));
        assert!(light.contains("\"Window\"=\"255 255 255\""));
    }

    #[test]
    fn portal_reply() {
        assert_eq!(parse_portal_scheme("(<<uint32 1>>,)\n"), Some(true));
        assert_eq!(parse_portal_scheme("(<<uint32 2>>,)"), Some(false));
        assert_eq!(parse_portal_scheme("(<<uint32 0>>,)"), Some(false));
        assert_eq!(parse_portal_scheme("garbage"), None);
    }
}
