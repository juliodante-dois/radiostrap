//! Fonts that make Studio's UI text match Windows: Selawik for Segoe UI, Source Sans Pro as the UI font, `ClearType`.
//!
//! Values come from `TuxBlox`'s prefix setup; unverified against Windows screenshots.

use std::fmt::Write as _;
use std::fs::{self, File};
use std::io;
use std::path::Path;

use zip::ZipArchive;

use crate::context::Context;
use crate::deploy::download;
use crate::error::{Error, IoContext, Result};
use crate::registry::command_output;

/// Microsoft's open Segoe UI metric-compatible family (OFL).
pub const SELAWIK_URL: &str =
    "https://github.com/microsoft/Selawik/releases/download/1.01/Selawik_Release.zip";
/// SHA-256 of [`SELAWIK_URL`].
pub const SELAWIK_SHA256: &str = "3f62c51e05e3b5a1e6241cf92a371f0be2ea1183aa87b30718bbd40832a8d423";
/// Font files taken from the Selawik archive.
pub const SELAWIK_FILES: [&str; 5] = [
    "selawk.ttf",
    "selawkb.ttf",
    "selawkl.ttf",
    "selawksb.ttf",
    "selawksl.ttf",
];
/// Fonts Studio ships in `content/fonts` that Windows Studio's UI uses.
pub const STUDIO_FONTS: [&str; 5] = [
    "SourceSansPro-Regular.ttf",
    "SourceSansPro-Semibold.ttf",
    "SourceSansPro-Bold.ttf",
    "SourceSansPro-Light.ttf",
    "SourceSansPro-It.ttf",
];
/// Face used for Wine's system UI fonts (menus, captions, message boxes).
pub const UI_FONT: &str = "Source Sans Pro";
/// Point size of [`UI_FONT`].
pub const UI_POINTS: i32 = 9;

const REPLACEMENTS: [(&str, &str); 4] = [
    ("Segoe UI", "Selawik"),
    ("Segoe UI Semibold", "Selawik Semibold"),
    ("Segoe UI Light", "Selawik Light"),
    ("Segoe UI Semilight", "Selawik Semilight"),
];
const METRIC_FONTS: [&str; 6] = [
    "MessageFont",
    "MenuFont",
    "StatusFont",
    "CaptionFont",
    "SmCaptionFont",
    "IconFont",
];

/// Font smoothing to request from Wine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Smoothing {
    /// Subpixel (`ClearType`) instead of greyscale antialiasing.
    pub cleartype: bool,
    /// Subpixel order is blue-green-red.
    pub bgr: bool,
}

impl Default for Smoothing {
    fn default() -> Self {
        Self {
            cleartype: true,
            bgr: false,
        }
    }
}

/// Read `Xft.rgba` from `xrdb -query` output; `None` when absent or unknown.
#[must_use]
pub fn parse_xft_rgba(xrdb_output: &str) -> Option<Smoothing> {
    let value = xrdb_output
        .lines()
        .find_map(|line| line.strip_prefix("Xft.rgba:"))?
        .trim();
    match value {
        "rgb" | "vrgb" => Some(Smoothing {
            cleartype: true,
            bgr: false,
        }),
        "bgr" | "vbgr" => Some(Smoothing {
            cleartype: true,
            bgr: true,
        }),
        "none" => Some(Smoothing {
            cleartype: false,
            bgr: false,
        }),
        _ => None,
    }
}

/// Ask the desktop how text is smoothed: `xrdb` first, then GNOME gsettings.
#[must_use]
pub fn host_smoothing() -> Smoothing {
    if let Some(smoothing) = command_output("xrdb", &["-query"])
        .as_deref()
        .and_then(parse_xft_rgba)
    {
        return smoothing;
    }
    let antialiasing = command_output(
        "gsettings",
        &["get", "org.gnome.desktop.interface", "font-antialiasing"],
    );
    match antialiasing.as_deref().map(str::trim) {
        Some("'grayscale'" | "'none'") => Smoothing {
            cleartype: false,
            bgr: false,
        },
        _ => Smoothing::default(),
    }
}

/// A 92-byte `LOGFONTW` for `family` at `points` (96 DPI), as a `.reg` `hex:` value.
#[must_use]
pub fn logfont_hex(family: &str, points: i32) -> String {
    let mut bytes = [0_u8; 92];
    let height = -((points * 96 + 36) / 72);
    let face = family.encode_utf16().take(31).flat_map(u16::to_le_bytes);
    let fields = height
        .to_le_bytes()
        .into_iter()
        .enumerate()
        .chain(
            400_i32
                .to_le_bytes()
                .into_iter()
                .enumerate()
                .map(|(i, b)| (16 + i, b)),
        )
        .chain(std::iter::once((23, 1)))
        .chain(face.enumerate().map(|(i, b)| (28 + i, b)));
    for (offset, value) in fields {
        if let Some(slot) = bytes.get_mut(offset) {
            *slot = value;
        }
    }
    let mut out = String::from("hex:");
    for (index, byte) in bytes.iter().enumerate() {
        let separator = if index == 0 { "" } else { "," };
        let _ = write!(out, "{separator}{byte:02x}");
    }
    out
}

/// `.reg` section: Segoe UI replacements, UI fonts and smoothing.
#[must_use]
pub fn reg_section(smoothing: Smoothing) -> String {
    let mut out = String::from("[HKEY_CURRENT_USER\\Software\\Wine\\Fonts\\Replacements]\r\n");
    for (from, to) in REPLACEMENTS {
        let _ = write!(out, "\"{from}\"=\"{to}\"\r\n");
    }
    out.push_str("\r\n[HKEY_CURRENT_USER\\Control Panel\\Desktop\\WindowMetrics]\r\n");
    let logfont = logfont_hex(UI_FONT, UI_POINTS);
    for name in METRIC_FONTS {
        let _ = write!(out, "\"{name}\"={logfont}\r\n");
    }
    let kind = if smoothing.cleartype { 2 } else { 1 };
    let orientation = u32::from(!smoothing.bgr);
    let _ = write!(
        out,
        "\r\n[HKEY_CURRENT_USER\\Control Panel\\Desktop]\r\n\
         \"FontSmoothing\"=\"2\"\r\n\
         \"FontSmoothingType\"=dword:{kind:08x}\r\n\
         \"FontSmoothingOrientation\"=dword:{orientation:08x}\r\n\r\n"
    );
    out
}

/// Put Studio's Source Sans Pro and Selawik into `C:\windows\Fonts` (Wine loads every font there).
///
/// # Errors
/// Returns an error when a copy, download or extraction fails.
pub fn ensure_files(ctx: &Context, version_dir: &Path) -> Result<()> {
    let fonts = ctx.dirs.prefix().join("drive_c/windows/Fonts");
    fs::create_dir_all(&fonts).io_context(format!("creating {}", fonts.display()))?;
    copy_studio_fonts(&version_dir.join("content/fonts"), &fonts)?;
    if SELAWIK_FILES.iter().all(|name| fonts.join(name).is_file()) {
        return Ok(());
    }
    let archive = ctx.dirs.downloads().join("Selawik_Release-1.01.zip");
    let cached = archive.is_file() && download::sha256_hex_of(&archive)? == SELAWIK_SHA256;
    if !cached {
        log::info!("downloading Selawik fonts");
        download::fetch_file(&ctx.http, SELAWIK_URL, &archive, Some(SELAWIK_SHA256))?;
    }
    extract_selawik(&archive, &fonts)
}

fn copy_studio_fonts(source: &Path, fonts: &Path) -> Result<()> {
    for name in STUDIO_FONTS {
        let from = source.join(name);
        let Ok(meta) = fs::metadata(&from) else {
            log::debug!("{} missing; skipped", from.display());
            continue;
        };
        let to = fonts.join(name);
        if fs::metadata(&to).is_ok_and(|m| m.len() == meta.len()) {
            continue;
        }
        fs::copy(&from, &to).io_context(format!("copying {}", from.display()))?;
    }
    Ok(())
}

fn extract_selawik(archive_path: &Path, fonts: &Path) -> Result<()> {
    let zip_error = |source| Error::Zip {
        context: format!("reading {}", archive_path.display()),
        source,
    };
    let file =
        File::open(archive_path).io_context(format!("opening {}", archive_path.display()))?;
    let mut archive = ZipArchive::new(file).map_err(zip_error)?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(zip_error)?;
        let raw = entry.name().map_err(zip_error)?.into_owned();
        let Some(name) = raw.rsplit('/').next().filter(|n| SELAWIK_FILES.contains(n)) else {
            continue;
        };
        let target = fonts.join(name);
        let mut out = File::create(&target).io_context(format!("creating {}", target.display()))?;
        io::copy(&mut entry, &mut out).io_context(format!("writing {}", target.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logfont_layout() {
        let hex = logfont_hex("Source Sans Pro", 9);
        assert!(hex.starts_with("hex:f4,ff,ff,ff"));
        let bytes: Vec<&str> = hex.trim_start_matches("hex:").split(',').collect();
        assert_eq!(bytes.len(), 92);
        assert_eq!(&bytes[16..18], ["90", "01"]);
        assert_eq!(bytes[23], "01");
        assert_eq!(&bytes[28..30], ["53", "00"]);
    }

    #[test]
    fn xft_rgba() {
        assert_eq!(
            parse_xft_rgba("Xft.dpi:\t96\nXft.rgba:\tbgr\n"),
            Some(Smoothing {
                cleartype: true,
                bgr: true
            })
        );
        assert_eq!(
            parse_xft_rgba("Xft.rgba:\tnone\n").map(|s| s.cleartype),
            Some(false)
        );
        assert_eq!(parse_xft_rgba("Xft.rgba:\tweird\n"), None);
        assert_eq!(parse_xft_rgba("garbage"), None);
    }

    #[test]
    #[ignore = "downloads Selawik from GitHub"]
    fn installs_fonts_into_prefix() {
        let tmp = tempfile::tempdir().unwrap();
        let ctx = Context {
            dirs: crate::paths::Dirs::under(tmp.path()),
            config: crate::config::Config::default(),
            http: crate::http::Http::new(),
            session_log: None,
        };
        let version_dir = tmp.path().join("version");
        fs::create_dir_all(version_dir.join("content/fonts")).unwrap();
        fs::write(
            version_dir.join("content/fonts/SourceSansPro-Regular.ttf"),
            "x",
        )
        .unwrap();
        ensure_files(&ctx, &version_dir).unwrap();
        let fonts = ctx.dirs.prefix().join("drive_c/windows/Fonts");
        for name in SELAWIK_FILES.iter().chain(&["SourceSansPro-Regular.ttf"]) {
            assert!(fonts.join(name).is_file(), "{name} missing");
        }
        // Second run reuses everything.
        ensure_files(&ctx, &version_dir).unwrap();
    }

    #[test]
    fn section_content() {
        let reg = reg_section(Smoothing::default());
        assert!(reg.contains("\"Segoe UI\"=\"Selawik\""));
        assert!(reg.contains("\"FontSmoothingType\"=dword:00000002"));
        assert!(reg.contains("\"FontSmoothingOrientation\"=dword:00000001"));
        assert!(reg.contains("\"MenuFont\"=hex:f4,ff"));
    }
}
