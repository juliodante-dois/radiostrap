//! Launch the installed Studio through the runner.

use std::ffi::OsString;
use std::process::ExitStatus;

use crate::context::Context;
use crate::deploy::{self, version};
use crate::error::{Error, IoContext, Result};
use crate::runner::Runner;

/// Launch Studio with `args` and wait for it to exit.
///
/// # Errors
/// Returns [`Error::Deploy`] when Studio is not installed, or an I/O error on spawn failure.
pub fn launch(ctx: &Context, runner: &dyn Runner, args: &[OsString]) -> Result<ExitStatus> {
    let Some(installed) = deploy::installed_version(ctx)? else {
        return Err(Error::Deploy(
            "Studio not installed; run `radiostrap install`".to_owned(),
        ));
    };
    let exe = deploy::versions_dir(runner)
        .join(installed.as_str())
        .join("RobloxStudioBeta.exe");
    if !exe.is_file() {
        return Err(Error::Deploy(format!(
            "{} is missing; run `radiostrap install --force`",
            exe.display()
        )));
    }
    match version::latest(&ctx.http) {
        Ok(latest) if latest != installed => {
            log::info!(
                "Studio {latest} is available (installed {installed}); run `radiostrap update`"
            );
        }
        Ok(_) => {}
        Err(error) => log::debug!("update check skipped: {error}"),
    }
    let mut command_args = vec![exe.into_os_string()];
    command_args.extend(ctx.config.studio.extra_args.iter().map(OsString::from));
    command_args.extend_from_slice(args);
    log::info!("starting Studio {installed} via {}", runner.kind());
    runner
        .command(&command_args)
        .status()
        .io_context(format!("running {}", runner.binary().display()))
}
