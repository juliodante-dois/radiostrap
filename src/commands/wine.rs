//! `wine`: run an arbitrary program inside the prefix (debugging aid).

use std::ffi::OsString;
use std::process::ExitCode;

use super::exit_code;
use crate::context::Context;
use crate::error::{IoContext, Result};
use crate::runner;

/// Run `radiostrap wine -- <args>`.
///
/// # Errors
/// Returns an error when the runner cannot be spawned.
pub fn run(ctx: &Context, args: &[OsString]) -> Result<ExitCode> {
    let runner = runner::select(&ctx.config, &ctx.dirs)?;
    let status = runner
        .command(args)
        .status()
        .io_context(format!("running {}", runner.binary().display()))?;
    Ok(exit_code(status))
}
