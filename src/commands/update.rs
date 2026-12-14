//! `update`: install the latest Studio if newer.

use std::process::ExitCode;

use crate::context::Context;
use crate::deploy::{self, version};
use crate::error::Result;
use crate::runner;

/// Run `radiostrap update`.
///
/// # Errors
/// Returns an error when the version check or install fails.
pub fn run(ctx: &Context) -> Result<ExitCode> {
    let runner = runner::select(&ctx.config, &ctx.dirs)?;
    deploy::webview::ensure_installed(ctx, &*runner)?;
    let latest = version::latest(&ctx.http)?;
    if deploy::installed_version(ctx)?.as_ref() == Some(&latest) {
        log::info!("Studio {latest} is up to date");
        return Ok(ExitCode::SUCCESS);
    }
    deploy::install(ctx, &*runner, &latest, false)?;
    log::info!("updated to Studio {latest}");
    Ok(ExitCode::SUCCESS)
}
