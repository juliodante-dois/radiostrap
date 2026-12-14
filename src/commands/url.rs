//! `url`: hand a `roblox-studio:` URI to Studio (browser login flow).

use std::ffi::OsString;
use std::process::ExitCode;

use super::exit_code;
use crate::context::Context;
use crate::error::{Error, Result};
use crate::{runner, studio};

const ALLOWED_SCHEMES: [&str; 2] = ["roblox-studio", "roblox-studio-auth"];

/// Accept only Studio URL schemes.
///
/// # Errors
/// Returns [`Error::Usage`] for any other scheme.
pub fn validate_uri(uri: &str) -> Result<()> {
    let allowed = uri.split_once(':').is_some_and(|(scheme, _)| {
        ALLOWED_SCHEMES
            .iter()
            .any(|s| scheme.eq_ignore_ascii_case(s))
    });
    if allowed {
        Ok(())
    } else {
        Err(Error::Usage(format!(
            "unsupported URI {uri:?}; only roblox-studio: and roblox-studio-auth: are accepted"
        )))
    }
}

/// Run `radiostrap url <uri>`.
///
/// # Errors
/// Returns [`Error::Usage`] for bad schemes, or a launch error.
pub fn run(ctx: &Context, uri: &str) -> Result<ExitCode> {
    validate_uri(uri)?;
    let runner = runner::select(&ctx.config, &ctx.dirs)?;
    studio::launch(ctx, &*runner, &[OsString::from(uri)]).map(exit_code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_foreign_schemes() {
        assert!(matches!(validate_uri("https://x"), Err(Error::Usage(_))));
        assert!(matches!(validate_uri("nocolon"), Err(Error::Usage(_))));
        assert!(validate_uri("roblox-studio:1+launchmode:edit").is_ok());
        assert!(validate_uri("roblox-studio-auth:abc").is_ok());
    }
}
