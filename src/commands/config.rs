//! `config show|path`.

use std::process::ExitCode;

use super::write_stdout;
use crate::context::Context;
use crate::error::{Error, Result};

/// Print the effective configuration as TOML.
///
/// # Errors
/// Returns an error when serialisation or writing fails.
pub fn show(ctx: &Context) -> Result<ExitCode> {
    let text = toml::to_string(&ctx.config).map_err(|e| Error::Config {
        path: ctx.dirs.config_file(),
        message: e.to_string(),
    })?;
    write_stdout(&text)?;
    Ok(ExitCode::SUCCESS)
}

/// Print the config file path.
///
/// # Errors
/// Returns an error when writing fails.
pub fn path(ctx: &Context) -> Result<ExitCode> {
    write_stdout(&format!("{}\n", ctx.dirs.config_file().display()))?;
    Ok(ExitCode::SUCCESS)
}
