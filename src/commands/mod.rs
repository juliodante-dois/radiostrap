//! One module per subcommand, each taking `&Context`.

pub mod config;
pub mod doctor;
pub mod install;
pub mod kill;
pub mod mcp;
pub mod register;
pub mod rojo;
pub mod run;
pub mod self_update;
pub mod update;
pub mod url;
pub mod wine;

use std::io::Write;
use std::process::{ExitCode, ExitStatus};

use crate::error::{IoContext, Result};

/// Write `text` to stdout. Only `doctor`, `config` and `mcp --print-config` may call this.
///
/// # Errors
/// Returns an I/O error when stdout is closed.
pub fn write_stdout(text: &str) -> Result<()> {
    let mut stdout = std::io::stdout().lock();
    stdout
        .write_all(text.as_bytes())
        .io_context("writing to stdout")
}

/// Map a child exit status to our exit code (signals become 1).
pub fn exit_code(status: ExitStatus) -> ExitCode {
    status.code().map_or(ExitCode::from(1), |code| {
        ExitCode::from(u8::try_from(code).unwrap_or(1))
    })
}
