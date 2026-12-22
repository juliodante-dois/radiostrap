//! `self-update`: install the latest Radiostrap release if newer.

use std::process::ExitCode;

use crate::context::Context;
use crate::error::Result;
use crate::selfupdate;

/// Run `radiostrap self-update [--check]`.
///
/// # Errors
/// Returns an error when the check, verification or replacement fails.
pub fn run(ctx: &Context, check_only: bool) -> Result<ExitCode> {
    let Some(update) = selfupdate::available(&ctx.http)? else {
        log::info!("Radiostrap {} is up to date", env!("CARGO_PKG_VERSION"));
        return Ok(ExitCode::SUCCESS);
    };
    if check_only {
        log::info!(
            "Radiostrap {} is available; run `radiostrap self-update`",
            update.version
        );
        return Ok(ExitCode::SUCCESS);
    }
    selfupdate::install(&ctx.http, &update)?;
    log::info!(
        "updated Radiostrap to {}; it applies on the next start",
        update.version
    );
    Ok(ExitCode::SUCCESS)
}
