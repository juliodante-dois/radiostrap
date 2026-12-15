//! `rojo-plugin`: install Rojo's Studio plugin into the prefix.

use std::process::ExitCode;

use crate::context::Context;
use crate::error::Result;
use crate::{rojo, runner};

/// Run `radiostrap rojo-plugin [--version V]`.
///
/// Version: the argument, else the `rojo` CLI's, else the latest release.
///
/// # Errors
/// Returns an error when no runner is found or the install fails.
pub fn run(ctx: &Context, version: Option<String>) -> Result<ExitCode> {
    let runner = runner::select(&ctx.config, &ctx.dirs)?;
    let version = match version.or_else(rojo::cli_version) {
        Some(version) => version,
        None => rojo::latest_version(&ctx.http)?,
    };
    rojo::install(ctx, &*runner, &version)?;
    Ok(ExitCode::SUCCESS)
}
