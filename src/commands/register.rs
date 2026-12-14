//! `register`: install the desktop entry and URL handlers.

use std::process::ExitCode;

use crate::context::Context;
use crate::desktop;
use crate::error::{IoContext, Result};

/// Run `radiostrap register`.
///
/// # Errors
/// Returns an error when the desktop entry cannot be written or registered.
pub fn run(ctx: &Context) -> Result<ExitCode> {
    let exe = std::env::current_exe().io_context("locating radiostrap executable")?;
    desktop::register(&ctx.dirs, &exe)?;
    Ok(ExitCode::SUCCESS)
}
