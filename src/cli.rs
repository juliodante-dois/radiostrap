//! Argument parsing and dispatch.

use std::ffi::OsString;
use std::process::ExitCode;

use lexopt::prelude::*;

use crate::commands;
use crate::config::Config;
use crate::context::Context;
use crate::error::{Error, Result};
use crate::http::Http;
use crate::paths::Dirs;

/// Usage text.
pub const USAGE: &str = "\
Usage: radiostrap [--headless] [COMMAND]

Without a command, radiostrap opens the GUI.

Commands:
  install [--force]      Create the prefix and install the latest Roblox Studio
  update                 Install the latest Studio if newer
  self-update [--check]  Install the latest Radiostrap if newer (--check only looks)
  run [-- ARGS]          Launch Studio
  url URI                Open a roblox-studio: / roblox-studio-auth: URI
  mcp [--print-config]   Bridge Studio's MCP server over stdio
  register               Register the Studio URL scheme handlers
  doctor                 Check the environment
  kill                   Stop all processes in the prefix
  config show|path       Show effective config or its path
  wine -- ARGS           Run a program inside the prefix
  rojo-plugin [--version V] Install Rojo's Studio plugin (matches the rojo CLI)

Options:
  --headless             Never open the GUI (print help when no command is given)
  -h, --help             Print help
  -V, --version          Print version";

/// A parsed command line.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    /// `install`
    Install { force: bool },
    /// `update`
    Update,
    /// `self-update`
    SelfUpdate { check_only: bool },
    /// `run`
    Run(Vec<OsString>),
    /// `url`
    Url(String),
    /// `mcp`
    Mcp { print_config: bool },
    /// `register`
    Register,
    /// `doctor`
    Doctor,
    /// `kill`
    Kill,
    /// `config show`
    ConfigShow,
    /// `config path`
    ConfigPath,
    /// `wine`
    Wine(Vec<OsString>),
    /// `rojo-plugin`
    RojoPlugin { version: Option<String> },
    /// No command with a display: open the GUI.
    Gui,
    /// `--help`
    Help,
    /// `--version`
    Version,
}

impl Command {
    /// Short name used in session log file names.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Install { .. } => "install",
            Self::Update => "update",
            Self::SelfUpdate { .. } => "self-update",
            Self::Run(_) => "run",
            Self::Url(_) => "url",
            Self::Mcp { .. } => "mcp",
            Self::Register => "register",
            Self::Doctor => "doctor",
            Self::Kill => "kill",
            Self::ConfigShow | Self::ConfigPath => "config",
            Self::Wine(_) => "wine",
            Self::RojoPlugin { .. } => "rojo-plugin",
            Self::Gui => "gui",
            Self::Help | Self::Version => "help",
        }
    }
}

fn usage(error: impl std::fmt::Display) -> Error {
    Error::Usage(error.to_string())
}

/// Remaining raw arguments, dropping one leading `--`.
fn rest(parser: &mut lexopt::Parser) -> Result<Vec<OsString>> {
    let mut args: Vec<OsString> = parser.raw_args().map_err(usage)?.collect();
    if args.first().is_some_and(|a| a == "--") {
        args.remove(0);
    }
    Ok(args)
}

fn finish(parser: &mut lexopt::Parser, command: Command) -> Result<Command> {
    match parser.next().map_err(usage)? {
        None => Ok(command),
        Some(arg) => Err(usage(arg.unexpected())),
    }
}

fn parse_install(parser: &mut lexopt::Parser) -> Result<Command> {
    let mut force = false;
    while let Some(arg) = parser.next().map_err(usage)? {
        match arg {
            Long("force") => force = true,
            other => return Err(usage(other.unexpected())),
        }
    }
    Ok(Command::Install { force })
}

fn parse_self_update(parser: &mut lexopt::Parser) -> Result<Command> {
    let mut check_only = false;
    while let Some(arg) = parser.next().map_err(usage)? {
        match arg {
            Long("check") => check_only = true,
            other => return Err(usage(other.unexpected())),
        }
    }
    Ok(Command::SelfUpdate { check_only })
}

fn parse_mcp(parser: &mut lexopt::Parser) -> Result<Command> {
    let mut print_config = false;
    while let Some(arg) = parser.next().map_err(usage)? {
        match arg {
            Long("print-config") => print_config = true,
            other => return Err(usage(other.unexpected())),
        }
    }
    Ok(Command::Mcp { print_config })
}

fn parse_rojo(parser: &mut lexopt::Parser) -> Result<Command> {
    let mut version = None;
    while let Some(arg) = parser.next().map_err(usage)? {
        match arg {
            Long("version") => {
                version = Some(parser.value().map_err(usage)?.string().map_err(usage)?);
            }
            other => return Err(usage(other.unexpected())),
        }
    }
    Ok(Command::RojoPlugin { version })
}

fn parse_subcommand(name: &str, parser: &mut lexopt::Parser) -> Result<Command> {
    match name {
        "install" => parse_install(parser),
        "update" => finish(parser, Command::Update),
        "self-update" => parse_self_update(parser),
        "run" => Ok(Command::Run(rest(parser)?)),
        "url" => {
            let uri = parser.value().map_err(usage)?.string().map_err(usage)?;
            finish(parser, Command::Url(uri))
        }
        "mcp" => parse_mcp(parser),
        "register" => finish(parser, Command::Register),
        "doctor" => finish(parser, Command::Doctor),
        "kill" => finish(parser, Command::Kill),
        "config" => match parser
            .value()
            .map_err(usage)?
            .string()
            .map_err(usage)?
            .as_str()
        {
            "show" => finish(parser, Command::ConfigShow),
            "path" => finish(parser, Command::ConfigPath),
            other => Err(Error::Usage(format!("unknown config action `{other}`"))),
        },
        "wine" => Ok(Command::Wine(rest(parser)?)),
        "rojo-plugin" => parse_rojo(parser),
        other => Err(Error::Usage(format!("unknown command `{other}`"))),
    }
}

/// Whether a GUI can open: built with the `gui` feature and a display is reachable.
fn gui_available() -> bool {
    let set = |name| std::env::var_os(name).is_some_and(|v| !v.is_empty());
    cfg!(feature = "gui") && (set("WAYLAND_DISPLAY") || set("DISPLAY"))
}

/// Parse arguments (without the program name).
///
/// # Errors
/// Returns [`Error::Usage`] for unknown commands or options.
pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Command> {
    parse_with(args, gui_available())
}

/// [`parse`] with the GUI availability given; no command opens the GUI only when `gui` is true
/// and `--headless` is absent.
///
/// # Errors
/// Returns [`Error::Usage`] for unknown commands or options.
pub fn parse_with(args: impl IntoIterator<Item = OsString>, gui: bool) -> Result<Command> {
    let mut parser = lexopt::Parser::from_args(args);
    let mut headless = false;
    loop {
        match parser.next().map_err(usage)? {
            Some(Long("headless")) => headless = true,
            None if gui && !headless => return Ok(Command::Gui),
            None | Some(Short('h') | Long("help")) => return Ok(Command::Help),
            Some(Short('V') | Long("version")) => return Ok(Command::Version),
            Some(Value(name)) => {
                let name = name.string().map_err(usage)?;
                return parse_subcommand(&name, &mut parser);
            }
            Some(other) => return Err(usage(other.unexpected())),
        }
    }
}

fn build_context() -> Result<Context> {
    let dirs = Dirs::from_env()?;
    let config = Config::load(&dirs.config_file())?;
    Ok(Context {
        dirs,
        config,
        http: Http::new(),
        session_log: None,
    })
}

/// Parse `args`, run the command and return the process exit code.
///
/// # Errors
/// Returns any error produced by parsing or by the command.
pub fn run(args: impl IntoIterator<Item = OsString>) -> Result<ExitCode> {
    let command = parse(args)?;
    // Remember the path before a self-update can replace the file.
    let _ = crate::paths::executable();
    match command {
        Command::Help => {
            return commands::write_stdout(&format!("{USAGE}\n")).map(|()| ExitCode::SUCCESS);
        }
        Command::Version => {
            let text = format!("radiostrap {}\n", env!("CARGO_PKG_VERSION"));
            return commands::write_stdout(&text).map(|()| ExitCode::SUCCESS);
        }
        Command::Mcp { print_config: true } => return commands::mcp::print_config(),
        _ => {}
    }
    let mut ctx = build_context()?;
    // MCP owns the terminal's streams: log to file only. The GUI logs to stderr too.
    ctx.session_log = crate::log::init(
        &ctx.dirs.logs(),
        !matches!(command, Command::Mcp { .. }),
        command.name(),
    );
    match Config::ensure_file(&ctx.dirs.config_file()) {
        Ok(true) => log::info!(
            "created example config {}",
            ctx.dirs.config_file().display()
        ),
        Ok(false) => {}
        Err(error) => log::warn!("could not create the example config: {error}"),
    }
    // `main` already prints the error on stderr; record it in the session log too.
    dispatch(&ctx, command)
        .inspect_err(|error| log::error!(target: crate::log::FILE_ONLY, "{error}"))
}

fn dispatch(ctx: &Context, command: Command) -> Result<ExitCode> {
    match command {
        Command::Install { force } => commands::install::run(ctx, force),
        Command::Update => commands::update::run(ctx),
        Command::SelfUpdate { check_only } => commands::self_update::run(ctx, check_only),
        Command::Run(args) => commands::run::run(ctx, &args),
        Command::Url(uri) => commands::url::run(ctx, &uri),
        Command::Mcp { .. } => commands::mcp::run(ctx),
        Command::Register => commands::register::run(ctx),
        Command::Doctor => commands::doctor::run(ctx),
        Command::Kill => commands::kill::run(ctx),
        Command::ConfigShow => commands::config::show(ctx),
        Command::ConfigPath => commands::config::path(ctx),
        Command::Wine(args) => commands::wine::run(ctx, &args),
        Command::RojoPlugin { version } => commands::rojo::run(ctx, version),
        Command::Gui => open_gui(ctx),
        Command::Help | Command::Version => Ok(ExitCode::SUCCESS),
    }
}

#[cfg(feature = "gui")]
fn open_gui(ctx: &Context) -> Result<ExitCode> {
    crate::gui::run(ctx)
}

#[cfg(not(feature = "gui"))]
fn open_gui(_ctx: &Context) -> Result<ExitCode> {
    Err(Error::Usage(
        "this build has no GUI; rebuild with the `gui` feature".to_owned(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(args: &[&str]) -> Result<Command> {
        parse_with(args.iter().map(OsString::from), false)
    }

    #[test]
    fn gui_only_without_command_and_headless() {
        let with_display = |args: &[&str]| parse_with(args.iter().map(OsString::from), true);
        assert_eq!(with_display(&[]).unwrap(), Command::Gui);
        assert_eq!(with_display(&["--headless"]).unwrap(), Command::Help);
        assert_eq!(
            with_display(&["--headless", "run"]).unwrap(),
            Command::Run(vec![])
        );
        assert_eq!(with_display(&["doctor"]).unwrap(), Command::Doctor);
    }

    #[test]
    fn no_args_prints_help_and_run_is_explicit() {
        assert_eq!(p(&[]).unwrap(), Command::Help);
        assert_eq!(p(&["run"]).unwrap(), Command::Run(vec![]));
        assert_eq!(
            p(&["run", "--", "-x"]).unwrap(),
            Command::Run(vec!["-x".into()])
        );
    }

    #[test]
    fn subcommands() {
        assert_eq!(
            p(&["install", "--force"]).unwrap(),
            Command::Install { force: true }
        );
        assert_eq!(
            p(&["mcp", "--print-config"]).unwrap(),
            Command::Mcp { print_config: true }
        );
        assert_eq!(
            p(&["self-update"]).unwrap(),
            Command::SelfUpdate { check_only: false }
        );
        assert_eq!(
            p(&["self-update", "--check"]).unwrap(),
            Command::SelfUpdate { check_only: true }
        );
        assert_eq!(p(&["config", "path"]).unwrap(), Command::ConfigPath);
        assert_eq!(
            p(&["rojo-plugin", "--version", "7.7.1"]).unwrap(),
            Command::RojoPlugin {
                version: Some("7.7.1".into())
            }
        );
        assert_eq!(
            p(&["rojo-plugin"]).unwrap(),
            Command::RojoPlugin { version: None }
        );
        assert_eq!(
            p(&["url", "roblox-studio:x"]).unwrap(),
            Command::Url("roblox-studio:x".into())
        );
    }

    #[test]
    fn unknown_is_usage() {
        assert!(matches!(p(&["bogus"]), Err(Error::Usage(_))));
        assert!(matches!(p(&["--nope"]), Err(Error::Usage(_))));
        assert!(matches!(p(&["install", "--nope"]), Err(Error::Usage(_))));
        assert!(matches!(p(&["url"]), Err(Error::Usage(_))));
    }
}
