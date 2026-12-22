//! Radiostrap: install, update and run Roblox Studio on Linux, with MCP support for AI clients.

pub mod banner;
pub mod cli;
pub mod commands;
pub mod config;
#[cfg(feature = "gui")]
pub mod config_edit;
pub mod context;
pub mod deploy;
pub mod desktop;
pub mod dialogs;
pub mod display;
pub mod error;
pub mod fflags;
pub mod fonts;
#[cfg(feature = "gui")]
pub mod gui;
pub mod http;
pub mod log;
pub mod paths;
pub mod registry;
pub mod render;
pub mod rojo;
pub mod runner;
pub mod selfupdate;
pub mod studio;
pub mod theme;
