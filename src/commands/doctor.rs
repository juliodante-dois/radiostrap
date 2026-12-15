//! `doctor`: report environment health.

use std::fmt::Write as _;
use std::process::{Command, ExitCode};

use super::write_stdout;
use crate::context::Context;
use crate::error::Result;
use crate::paths::find_in_path;
use crate::{deploy, registry, rojo, runner};

/// Severity of a check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// Working.
    Ok,
    /// Degraded or optional.
    Warn,
    /// Broken.
    Fail,
}

impl Level {
    fn label(self) -> &'static str {
        match self {
            Self::Ok => "ok  ",
            Self::Warn => "warn",
            Self::Fail => "fail",
        }
    }
}

/// One doctor line.
pub struct Check {
    /// Severity.
    pub level: Level,
    /// Description.
    pub message: String,
}

fn check(level: Level, message: impl Into<String>) -> Check {
    Check {
        level,
        message: message.into(),
    }
}

/// Render checks, one per line.
#[must_use]
pub fn render(checks: &[Check]) -> String {
    checks.iter().fold(String::new(), |mut out, c| {
        let _ = writeln!(out, "{} {}", c.level.label(), c.message);
        out
    })
}

fn first_line(command: &mut Command) -> Option<String> {
    let output = command.output().ok().filter(|o| o.status.success())?;
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .map(str::to_owned)
}

fn runner_checks(ctx: &Context, checks: &mut Vec<Check>) -> Option<Box<dyn runner::Runner>> {
    match runner::select(&ctx.config, &ctx.dirs) {
        Ok(runner) => {
            let version = first_line(Command::new(runner.binary()).arg("--version"));
            checks.push(check(
                Level::Ok,
                format!(
                    "runner {}: {} ({})",
                    runner.kind(),
                    runner.binary().display(),
                    version.unwrap_or_else(|| "version unknown".to_owned())
                ),
            ));
            Some(runner)
        }
        Err(error) => {
            checks.push(check(Level::Fail, error.to_string()));
            None
        }
    }
}

fn tool_checks(checks: &mut Vec<Check>) {
    if find_in_path("xdg-mime").is_some() {
        checks.push(check(Level::Ok, "xdg-mime present"));
    } else {
        checks.push(check(
            Level::Warn,
            "xdg-mime missing; install xdg-utils to register URL handlers",
        ));
    }
    let vulkan = find_in_path("vulkaninfo").is_some_and(|bin| {
        Command::new(bin)
            .arg("--summary")
            .output()
            .is_ok_and(|o| o.status.success())
    });
    if vulkan {
        checks.push(check(
            Level::Ok,
            "Vulkan loader works (vulkaninfo --summary)",
        ));
    } else {
        checks.push(check(
            Level::Warn,
            "vulkaninfo missing or failing; install vulkan-tools and a GPU driver",
        ));
    }
}

fn studio_checks(ctx: &Context, runner: &dyn runner::Runner, checks: &mut Vec<Check>) {
    match deploy::installed_version(ctx) {
        Ok(Some(version)) => checks.push(check(Level::Ok, format!("Studio installed: {version}"))),
        Ok(None) => checks.push(check(
            Level::Fail,
            "Studio not installed; run `radiostrap install`",
        )),
        Err(error) => checks.push(check(Level::Fail, error.to_string())),
    }
    let bat = deploy::roblox_dir(runner).join("mcp.bat");
    if bat.is_file() {
        checks.push(check(Level::Ok, format!("{} present", bat.display())));
    } else {
        checks.push(check(
            Level::Warn,
            "mcp.bat missing; launch Studio and enable Assistant > Manage MCP Servers",
        ));
    }
}

fn rojo_checks(ctx: &Context, runner: &dyn runner::Runner, checks: &mut Vec<Check>) {
    let cli = rojo::cli_version();
    let plugin = rojo::installed_version(&ctx.dirs).filter(|_| rojo::plugin_path(runner).is_file());
    match (cli, plugin) {
        (Some(cli), Some(plugin)) if cli == plugin => {
            checks.push(check(Level::Ok, format!("rojo CLI {cli}, plugin {plugin}")));
        }
        (Some(cli), Some(plugin)) => checks.push(check(
            Level::Warn,
            format!("Rojo plugin {plugin} differs from CLI {cli}; run `radiostrap rojo-plugin`"),
        )),
        (Some(_), None) => checks.push(check(
            Level::Warn,
            "Rojo plugin missing; run `radiostrap rojo-plugin`",
        )),
        (None, Some(plugin)) => checks.push(check(Level::Ok, format!("Rojo plugin {plugin}"))),
        (None, None) => {}
    }
}

fn dialog_checks(runner: &dyn runner::Runner, checks: &mut Vec<Check>) {
    match runner::radiowine_info(runner.binary()) {
        Some(info) => checks.push(check(
            Level::Ok,
            format!("radiowine {info}: portal file dialogs and dock fix active"),
        )),
        None => checks.push(check(
            Level::Warn,
            "stock Wine/Proton: native file dialogs and dock-panel fix need radiowine \
             (~/Projetos/kaiserlabs/radiowine)",
        )),
    }
    let portal = registry::command_output(
        "gdbus",
        &[
            "introspect",
            "--session",
            "--dest",
            "org.freedesktop.portal.Desktop",
            "--object-path",
            "/org/freedesktop/portal/desktop",
        ],
    );
    if portal.is_some_and(|text| text.contains("org.freedesktop.portal.FileChooser")) {
        checks.push(check(Level::Ok, "xdg-desktop-portal FileChooser available"));
    } else {
        checks.push(check(
            Level::Warn,
            "xdg-desktop-portal FileChooser missing; install xdg-desktop-portal and a backend \
             (gtk, kde, gnome)",
        ));
    }
}

fn handler_check(checks: &mut Vec<Check>) {
    let query = first_line(Command::new("xdg-mime").args([
        "query",
        "default",
        "x-scheme-handler/roblox-studio",
    ]));
    match query.as_deref() {
        Some("radiostrap.desktop") => {
            checks.push(check(Level::Ok, "roblox-studio URL handler registered"));
        }
        other => checks.push(check(
            Level::Warn,
            format!("roblox-studio URL handler is {other:?}; run `radiostrap register`"),
        )),
    }
}

/// Collect all checks.
#[must_use]
pub fn collect(ctx: &Context) -> Vec<Check> {
    let mut checks = Vec::new();
    let runner = runner_checks(ctx, &mut checks);
    tool_checks(&mut checks);
    if let Some(runner) = runner {
        studio_checks(ctx, &*runner, &mut checks);
        rojo_checks(ctx, &*runner, &mut checks);
        dialog_checks(&*runner, &mut checks);
    }
    handler_check(&mut checks);
    checks
}

/// Run `radiostrap doctor`; exit 1 if any check fails.
///
/// # Errors
/// Returns an error when stdout is closed.
pub fn run(ctx: &Context) -> Result<ExitCode> {
    let checks = collect(ctx);
    write_stdout(&render(&checks))?;
    let failed = checks.iter().any(|c| c.level == Level::Fail);
    Ok(if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_levels() {
        let text = render(&[check(Level::Ok, "a"), check(Level::Fail, "b")]);
        assert_eq!(text, "ok   a\nfail b\n");
    }
}
