//! Startup banner printed by `run`: ASCII art plus the effective configuration.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;

use crate::fflags::FlagValue;

const ART: &str = r" ____              _  _              _
|  _ \   __ _   __| |(_)  ___   ___ | |_  _ __   __ _  _ __
| |_) | / _` | / _` || | / _ \ / __|| __|| '__| / _` || '_ \
|  _ < | (_| || (_| || || (_) |\__ \| |_ | |   | (_| || |_) |
|_| \_\ \__,_| \__,_||_| \___/ |___/ \__||_|    \__,_|| .__/
                                                      |_|
";

/// Everything the banner reports.
pub struct BannerInfo {
    /// Radiostrap version.
    pub version: String,
    /// Runner kind (`wine` / `umu`).
    pub runner: String,
    /// Runner executable.
    pub runner_binary: PathBuf,
    /// Installed Studio version, if any.
    pub studio_version: Option<String>,
    /// Chosen renderer.
    pub renderer: String,
    /// Wine theme setting.
    pub theme: String,
    /// `WebView2` runtime version (empty = disabled).
    pub webview: String,
    /// Effective `FFlags` (user + renderer).
    pub flags: BTreeMap<String, FlagValue>,
    /// User flags replaced by the renderer choice.
    pub overridden_flags: Vec<String>,
    /// Extra environment variable names from `[env]`.
    pub env_keys: Vec<String>,
    /// Extra Studio arguments from the config.
    pub extra_args: Vec<String>,
    /// Config file path.
    pub config_file: PathBuf,
    /// Session log path.
    pub session_log: Option<PathBuf>,
}

/// Render the banner text.
#[must_use]
pub fn render(info: &BannerInfo) -> String {
    let mut out = String::from(ART);
    let _ = writeln!(
        out,
        "  Roblox Studio on Linux, with MCP   v{}\n",
        info.version
    );
    let mut line = |label: &str, value: String| {
        let _ = writeln!(out, "  {label:<10} {value}");
    };
    line(
        "runner",
        format!("{} ({})", info.runner, info.runner_binary.display()),
    );
    line(
        "studio",
        info.studio_version
            .clone()
            .unwrap_or_else(|| "not installed".to_owned()),
    );
    line("renderer", info.renderer.clone());
    line("theme", info.theme.clone());
    line(
        "webview2",
        if info.webview.is_empty() {
            "disabled".to_owned()
        } else {
            info.webview.clone()
        },
    );
    line("config", info.config_file.display().to_string());
    if !info.env_keys.is_empty() {
        line("env", info.env_keys.join(", "));
    }
    if !info.extra_args.is_empty() {
        line("args", info.extra_args.join(" "));
    }
    line("fflags", format!("{} active", info.flags.len()));
    for (name, value) in &info.flags {
        let note = if info.overridden_flags.contains(name) {
            "  (set by renderer)"
        } else {
            ""
        };
        let _ = writeln!(out, "    {name} = {value}{note}");
    }
    if let Some(path) = &info.session_log {
        let _ = writeln!(out, "  {:<10} {}", "log", path.display());
    }
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_choices_and_flags() {
        let info = BannerInfo {
            version: "1.2.3".into(),
            runner: "umu".into(),
            runner_binary: "/usr/bin/umu-run".into(),
            studio_version: Some("version-abc".into()),
            renderer: "vulkan".into(),
            theme: "auto".into(),
            webview: String::new(),
            flags: BTreeMap::from([("DFIntX".to_owned(), FlagValue::Int(5))]),
            overridden_flags: vec![],
            env_keys: vec!["FOO".into()],
            extra_args: vec![],
            config_file: "/c/config.toml".into(),
            session_log: Some("/l/session.log".into()),
        };
        let text = render(&info);
        for needle in [
            "v1.2.3",
            "renderer   vulkan",
            "webview2   disabled",
            "DFIntX = 5",
            "env        FOO",
            "/l/session.log",
        ] {
            assert!(text.contains(needle), "missing {needle:?} in\n{text}");
        }
    }
}
