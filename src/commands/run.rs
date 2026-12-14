//! `run`: launch Studio.

use std::ffi::OsString;
use std::process::ExitCode;

use super::exit_code;
use crate::context::Context;
use crate::error::Result;
use crate::{runner, studio, theme};

/// Run `radiostrap run [-- args]`.
///
/// # Errors
/// Returns an error when Studio is missing or cannot be spawned.
pub fn run(ctx: &Context, args: &[OsString]) -> Result<ExitCode> {
    let runner = runner::select(&ctx.config, &ctx.dirs)?;
    if let Err(error) = theme::apply(ctx, &*runner) {
        log::warn!("could not apply theme: {error}");
    }
    studio::launch(ctx, &*runner, args).map(exit_code)
}
