//! Radiostrap binary entry point: parse args, run, map the result to an exit code.

use std::process::ExitCode;

use radiostrap::error::Error;

fn main() -> ExitCode {
    match radiostrap::cli::run(std::env::args_os().skip(1)) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error}");
            if matches!(error, Error::Usage(_)) {
                eprintln!("\n{}", radiostrap::cli::USAGE);
                return ExitCode::from(2);
            }
            ExitCode::from(1)
        }
    }
}
