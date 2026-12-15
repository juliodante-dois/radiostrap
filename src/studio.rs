//! Launch the installed Studio through the runner.

use std::ffi::OsString;
use std::fs;
use std::process::ExitStatus;

use crate::context::Context;
use crate::deploy::{self, version};
use crate::error::{Error, IoContext, Result};
use crate::runner::Runner;
use crate::{fflags, fonts};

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
    ctx.config.studio.display.preflight_env()?;
    apply_settings(ctx, runner, &installed)?;
    let mut command_args = desktop_prefix(&ctx.config.studio.virtual_desktop, args)?;
    command_args.push(exe.into_os_string());
    command_args.extend(ctx.config.studio.extra_args.iter().map(OsString::from));
    command_args.extend_from_slice(args);
    log::info!("starting Studio {installed} via {}", runner.kind());
    runner
        .command(&command_args)
        .status()
        .io_context(format!("running {}", runner.binary().display()))
}

/// Write the `FFlags` file and create the DXVK cache directory before starting Studio.
fn apply_settings(ctx: &Context, runner: &dyn Runner, installed: &version::Version) -> Result<()> {
    let studio = &ctx.config.studio;
    let effective = fflags::merge(studio.renderer, &studio.fflags);
    for name in &effective.overridden {
        log::warn!(
            "FFlag {name} is set by studio.renderer = {}; your value is ignored",
            studio.renderer
        );
    }
    let cache = ctx.dirs.cache();
    fs::create_dir_all(&cache).io_context(format!("creating {}", cache.display()))?;
    let version_dir = deploy::versions_dir(runner).join(installed.as_str());
    log::info!(
        "renderer {}; {} FFlags",
        studio.renderer,
        effective.flags.len()
    );
    fflags::apply(&version_dir, &effective.flags)?;
    if let Err(error) = fonts::ensure_files(ctx, &version_dir) {
        log::warn!("could not install fonts: {error}");
    }
    Ok(())
}

/// `explorer /desktop=...` arguments that put Studio in a Wine virtual desktop, or nothing.
///
/// Wine then moves windows itself instead of asking the window manager, which keeps dock-panel
/// drags inside Wine's own loop (unverified: depends on the Wine build).
/// Browser sign-in hand-offs (`roblox-studio-auth:`) must reach the running Studio, so they skip it.
fn desktop_prefix(spec: &str, args: &[OsString]) -> Result<Vec<OsString>> {
    if spec.is_empty() {
        return Ok(Vec::new());
    }
    let valid = spec.split_once('x').is_some_and(|(w, h)| {
        w.parse::<u32>().is_ok_and(|v| v > 0) && h.parse::<u32>().is_ok_and(|v| v > 0)
    });
    if !valid {
        return Err(Error::Config {
            path: std::path::PathBuf::from("studio.virtual_desktop"),
            message: format!("{spec:?} is not WIDTHxHEIGHT, e.g. \"1920x1080\""),
        });
    }
    let is_auth = args
        .first()
        .is_some_and(|arg| arg.to_string_lossy().starts_with("roblox-studio-auth:"));
    if is_auth {
        return Ok(Vec::new());
    }
    Ok(vec![
        OsString::from("explorer"),
        OsString::from(format!("/desktop=radiostrap,{spec}")),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virtual_desktop_arguments() {
        assert_eq!(desktop_prefix("", &[]).unwrap().len(), 0);
        let args = desktop_prefix("1920x1080", &[]).unwrap();
        assert_eq!(args, ["explorer", "/desktop=radiostrap,1920x1080"]);
        assert!(desktop_prefix("1920x", &[]).is_err());
        assert!(desktop_prefix("0x5", &[]).is_err());
        let auth = [OsString::from("roblox-studio-auth:abc")];
        assert_eq!(desktop_prefix("1920x1080", &auth).unwrap().len(), 0);
    }
}
