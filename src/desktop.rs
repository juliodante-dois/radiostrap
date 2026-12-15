//! Desktop entry and URL scheme handler registration.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::error::{Error, IoContext, Result};
use crate::paths::Dirs;

const SCHEMES: [&str; 2] = [
    "x-scheme-handler/roblox-studio",
    "x-scheme-handler/roblox-studio-auth",
];
const ENTRY_NAME: &str = "radiostrap.desktop";
/// Icon theme name; matches the GUI application id.
pub const ICON_NAME: &str = "org.kaiserlabs.Radiostrap";
const ICON_SVG: &str = include_str!("../assets/kit/app-icon.svg");

/// Write the app icon into the user icon theme so desktops and the GUI find it.
///
/// # Errors
/// Returns an error when the icon directory or file cannot be written.
pub fn install_icon(dirs: &Dirs) -> Result<()> {
    fs::create_dir_all(&dirs.icons).io_context(format!("creating {}", dirs.icons.display()))?;
    let path = dirs.icons.join(format!("{ICON_NAME}.svg"));
    fs::write(&path, ICON_SVG).io_context(format!("writing {}", path.display()))
}

/// Quote one `Exec` argument per the Desktop Entry specification.
fn quote_exec_arg(arg: &str) -> String {
    let needs_quotes = arg.chars().any(|c| " \t\"'\\><~|&;$*?#()`".contains(c));
    if !needs_quotes {
        return arg.replace('%', "%%");
    }
    let mut out = String::from("\"");
    for c in arg.chars() {
        match c {
            // Exec-level escape, then string-level escape of the backslash itself.
            '"' | '`' | '$' | '\\' => {
                out.push_str("\\\\");
                out.push(c);
            }
            '%' => out.push_str("%%"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Render the `.desktop` file for the executable at `exe`.
///
/// # Errors
/// Returns [`Error::Deploy`] when the path contains a control character.
pub fn render_desktop_entry(exe: &Path) -> Result<String> {
    let exe = exe.to_string_lossy();
    if exe.chars().any(char::is_control) {
        return Err(Error::Deploy(format!(
            "executable path {exe:?} contains control characters"
        )));
    }
    let mime: String = SCHEMES.iter().flat_map(|s| [s, ";"]).collect();
    Ok(format!(
        "[Desktop Entry]\nType=Application\nName=Roblox Studio\nIcon={ICON_NAME}\nExec={} url %u\nMimeType={mime}\nNoDisplay=true\n",
        quote_exec_arg(&exe)
    ))
}

/// Write the desktop entry and make it the default handler for Studio URLs.
///
/// # Errors
/// Returns an error when writing fails or `xdg-mime` exits non-zero.
pub fn register(dirs: &Dirs, exe: &Path) -> Result<()> {
    let entry = render_desktop_entry(exe)?;
    fs::create_dir_all(&dirs.applications)
        .io_context(format!("creating {}", dirs.applications.display()))?;
    let path = dirs.applications.join(ENTRY_NAME);
    fs::write(&path, entry).io_context(format!("writing {}", path.display()))?;
    install_icon(dirs)?;
    let status = Command::new("xdg-mime")
        .arg("default")
        .arg(ENTRY_NAME)
        .args(SCHEMES)
        .status()
        .io_context("running xdg-mime (install xdg-utils)")?;
    if !status.success() {
        return Err(Error::Deploy(format!(
            "xdg-mime default {ENTRY_NAME} failed: {status}"
        )));
    }
    log::info!("registered {} as Studio URL handler", path.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_spaces() {
        let text = render_desktop_entry(Path::new("/opt/my dir/radiostrap")).unwrap();
        assert!(
            text.contains("Exec=\"/opt/my dir/radiostrap\" url %u\n"),
            "{text}"
        );
        assert!(text.contains("x-scheme-handler/roblox-studio-auth;"));
    }

    #[test]
    fn entry_names_the_icon() {
        let text = render_desktop_entry(Path::new("/usr/bin/radiostrap")).unwrap();
        assert!(text.contains("Icon=org.kaiserlabs.Radiostrap\n"), "{text}");
    }

    #[test]
    fn install_icon_writes_svg() {
        let root = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(root.path());
        install_icon(&dirs).unwrap();
        let svg = fs::read_to_string(dirs.icons.join("org.kaiserlabs.Radiostrap.svg")).unwrap();
        assert!(svg.contains("<svg"));
    }

    #[test]
    fn plain_path_unquoted_and_percent_escaped() {
        let text = render_desktop_entry(Path::new("/usr/bin/radio%strap")).unwrap();
        assert!(text.contains("Exec=/usr/bin/radio%%strap url %u"), "{text}");
    }

    #[test]
    fn rejects_newline() {
        assert!(render_desktop_entry(Path::new("/a\nb")).is_err());
    }
}
