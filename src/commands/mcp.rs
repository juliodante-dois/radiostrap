//! `mcp`: bridge Studio's stdio MCP server to host-side AI clients.
//!
//! stdout belongs to the MCP protocol here: never print to it, never wrap the child's stdio.

use std::ffi::OsString;
use std::process::ExitCode;

use super::{exit_code, write_stdout};
use crate::context::Context;
use crate::deploy;
use crate::error::{Error, IoContext, Result};
use crate::runner::{self, Runner};

const MCP_BAT_HELP: &str = "mcp.bat not found; launch Studio once and enable \
Assistant > Manage MCP Servers > Enable Studio as MCP server";

/// Print the client config snippet for this binary.
///
/// # Errors
/// Returns an error when the executable path is unknown or not UTF-8.
pub fn print_config() -> Result<ExitCode> {
    let exe = std::env::current_exe().io_context("locating radiostrap executable")?;
    let exe = exe
        .to_str()
        .ok_or_else(|| Error::Runner(format!("executable path {} is not UTF-8", exe.display())))?;
    let config = serde_json::json!({
        "mcpServers": { "Roblox_Studio": { "command": exe, "args": ["mcp"] } }
    });
    write_stdout(&format!("{config}\n"))?;
    Ok(ExitCode::SUCCESS)
}

/// Command line (program and args) that starts the MCP server inside the prefix.
fn server_args(ctx: &Context, runner: &dyn Runner) -> Result<Vec<OsString>> {
    if deploy::roblox_dir(runner).join("mcp.bat").is_file() {
        return Ok(["cmd", "/c", "%LOCALAPPDATA%\\Roblox\\mcp.bat"]
            .map(OsString::from)
            .to_vec());
    }
    // unverified fallback: some Studio builds may ship StudioMCP.exe without mcp.bat.
    if let Some(version) = deploy::installed_version(ctx)? {
        let exe = deploy::versions_dir(runner)
            .join(version.as_str())
            .join("StudioMCP.exe");
        if exe.is_file() {
            return Ok(vec![exe.into_os_string()]);
        }
    }
    Err(Error::Runner(MCP_BAT_HELP.to_owned()))
}

/// Run `radiostrap mcp`: stdin/stdout/stderr pass straight through.
///
/// # Errors
/// Returns an error when the MCP launcher is missing or cannot be spawned.
pub fn run(ctx: &Context) -> Result<ExitCode> {
    let runner = runner::select(&ctx.config, &ctx.dirs)?;
    let args = server_args(ctx, &*runner)?;
    let mut command = runner.command(&args);
    // Wine diagnostics must never reach the protocol stream; not user-overridable.
    command.env("WINEDEBUG", "-all");
    let status = command
        .status()
        .io_context(format!("running {}", runner.binary().display()))?;
    Ok(exit_code(status))
}
