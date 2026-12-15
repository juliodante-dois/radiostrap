//! Build and import `.reg` files into the prefix.

use std::ffi::OsString;
use std::fs;
use std::process::Command;

use crate::context::Context;
use crate::error::{Error, IoContext, Result};
use crate::runner::Runner;

/// First lines of every `.reg` file `regedit` accepts.
pub const HEADER: &str = "Windows Registry Editor Version 5.00\r\n\r\n";

/// Write `sections` into one `.reg` file and import it with `regedit /S`.
/// Does nothing when `sections` is empty.
///
/// # Errors
/// Returns an error when the file cannot be written or `regedit` fails.
pub fn import(ctx: &Context, runner: &dyn Runner, sections: &[String]) -> Result<()> {
    if sections.is_empty() {
        return Ok(());
    }
    let mut text = String::from(HEADER);
    for section in sections {
        text.push_str(section);
    }
    fs::create_dir_all(&ctx.dirs.data)
        .io_context(format!("creating {}", ctx.dirs.data.display()))?;
    let path = ctx.dirs.data.join("prefix-settings.reg");
    fs::write(&path, text).io_context(format!("writing {}", path.display()))?;
    let args = [
        OsString::from("regedit"),
        OsString::from("/S"),
        path.into_os_string(),
    ];
    let status = runner.command(&args).status().io_context(format!(
        "importing registry settings via {}",
        runner.binary().display()
    ))?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::Runner(format!("regedit import failed: {status}")))
    }
}

/// Run `program args` and return its stdout when it exits successfully.
#[must_use]
pub fn command_output(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}
