//! `kill`: stop every process in the prefix.

use std::process::ExitCode;

use crate::context::Context;
use crate::error::{Error, IoContext, Result};
use crate::runner;

/// Run `radiostrap kill`.
///
/// # Errors
/// Returns an error when `wineserver -k` cannot run.
pub fn run(ctx: &Context) -> Result<ExitCode> {
    let runner = runner::select(&ctx.config, &ctx.dirs)?;
    let mut command = runner.kill_command();
    let program = command.get_program().display().to_string();
    let status = command.status().io_context(format!("running {program}"))?;
    if status.success() {
        Ok(ExitCode::SUCCESS)
    } else {
        Err(Error::Runner(format!("{program} failed: {status}")))
    }
}
