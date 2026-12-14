//! `install`: set up the prefix and install the latest Studio.

use std::ffi::OsString;
use std::process::ExitCode;

use crate::context::Context;
use crate::deploy::{self, version};
use crate::desktop;
use crate::error::{Error, IoContext, Result};
use crate::runner;

/// Run `radiostrap install [--force]`.
///
/// # Errors
/// Returns an error when the runner, download or extraction fails.
pub fn run(ctx: &Context, force: bool) -> Result<ExitCode> {
    let runner = runner::select(&ctx.config, &ctx.dirs)?;
    let prefix = ctx.dirs.prefix();
    std::fs::create_dir_all(&prefix).io_context(format!("creating {}", prefix.display()))?;
    log::info!("initialising prefix {}", prefix.display());
    let status = runner
        .command(&[OsString::from("wineboot"), OsString::from("-u")])
        .status()
        .io_context(format!("running {}", runner.binary().display()))?;
    if !status.success() {
        return Err(Error::Runner(format!(
            "wineboot -u via {} failed: {status}",
            runner.kind()
        )));
    }
    deploy::webview::ensure_installed(ctx, &*runner)?;
    let latest = version::latest(&ctx.http)?;
    deploy::install(ctx, &*runner, &latest, force)?;
    log::info!("installed Studio {latest}");
    register_handlers(ctx);
    Ok(ExitCode::SUCCESS)
}

/// Make Radiostrap the handler for Studio URLs so browser login hands off to it.
/// Failure is not fatal: `radiostrap register` can be run later.
fn register_handlers(ctx: &Context) {
    let result = std::env::current_exe()
        .io_context("locating radiostrap executable")
        .and_then(|exe| desktop::register(&ctx.dirs, &exe));
    if let Err(error) = result {
        log::warn!("{error}; run `radiostrap register` to retry");
    }
}
