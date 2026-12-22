//! `run`: launch Studio.

use std::ffi::OsString;
use std::process::ExitCode;

use super::{exit_code, mcp};
use crate::banner::{self, BannerInfo};
use crate::context::Context;
use crate::error::{Error, Result};
use crate::runner::Runner;
use crate::{deploy, dialogs, fflags, fonts, registry, rojo, runner, selfupdate, studio, theme};

/// Registry sections applied before every launch: theme, fonts, file-dialog policy.
fn prefix_settings(ctx: &Context) -> Vec<String> {
    let mut sections: Vec<String> = theme::section(ctx).into_iter().collect();
    sections.push(fonts::reg_section(fonts::host_smoothing()));
    sections.push(dialogs::reg_section(ctx.config.studio.file_dialog));
    sections
}

/// Collect what the banner reports.
fn banner_info(ctx: &Context, runner: &dyn Runner) -> Result<BannerInfo> {
    let studio = &ctx.config.studio;
    let effective = fflags::merge(studio.renderer, &studio.fflags);
    let mcp_wrapper = match mcp::ensure_wrapper(ctx) {
        Ok(path) => Some(path),
        Err(error) => {
            log::warn!("could not create the MCP wrapper: {error}");
            None
        }
    };
    Ok(BannerInfo {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        runner: runner.kind().to_owned(),
        runner_binary: runner.binary().to_path_buf(),
        radiowine: runner::radiowine_info(runner.binary()),
        studio_version: deploy::installed_version(ctx)?.map(|v| v.to_string()),
        renderer: studio.renderer.to_string(),
        display: studio.display.to_string(),
        virtual_desktop: studio.virtual_desktop.clone(),
        mcp_wrapper,
        mcp_ready: mcp::server_args(ctx, runner).is_ok(),
        theme: format!("{:?}", studio.theme).to_lowercase(),
        webview: studio.webview.clone(),
        flags: effective.flags,
        overridden_flags: effective.overridden,
        env_keys: ctx.config.env.keys().cloned().collect(),
        extra_args: studio.extra_args.clone(),
        config_file: ctx.dirs.config_file(),
        session_log: ctx.session_log.clone(),
    })
}

/// Run `radiostrap run [-- args]`.
///
/// # Errors
/// Returns an error when Studio is missing or cannot be spawned.
pub fn run(ctx: &Context, args: &[OsString]) -> Result<ExitCode> {
    let runner = runner::select(&ctx.config, &ctx.dirs)?;
    let text = banner::render(&banner_info(ctx, &*runner)?);
    // The banner is for people: stderr, so stdout stays clean.
    eprint!("{text}");
    log::info!("config: {}", ctx.dirs.config_file().display());
    if deploy::installed_version(ctx)?.is_none() {
        return Err(Error::Deploy(
            "Studio not installed; run `radiostrap install`".to_owned(),
        ));
    }
    if let Err(error) = registry::import(ctx, &*runner, &prefix_settings(ctx)) {
        log::warn!("could not apply prefix settings: {error}");
    }
    if let Err(error) = rojo::refresh(ctx, &*runner) {
        log::warn!("could not update the Rojo plugin: {error}");
    }
    if ctx.config.updates.check {
        selfupdate::notify_in_background();
    }
    let status = studio::launch(ctx, &*runner, args)?;
    log::info!("Studio exited: {status}");
    Ok(exit_code(status))
}
